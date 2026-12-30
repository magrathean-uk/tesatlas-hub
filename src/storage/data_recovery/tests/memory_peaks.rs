// SPDX-License-Identifier: AGPL-3.0-only

// Two steps whose memory must not follow the size of the data, each measured
// in a process of its own: the vacuum of the in-memory catalogue copy, and the
// re-signing of a restored catalogue's retained manifests. Synthetic data only.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::sync::Arc;

use rusqlite::params;

use super::*;
use crate::data_recovery::{
    cursor_reissue::regenerate_cursor_key,
    encrypted_backup::{MAX_CATALOGUE_IMAGE_BYTES, clear_hook, copy_catalogue_into_memory},
};

const MIB: u64 = 1024 * 1024;
const ROW_BYTES: u64 = 64 * 1024;
/// Just below the size from which a run copies through scratch.
const IN_MEMORY_CATALOGUE_BYTES: u64 = MAX_CATALOGUE_IMAGE_BYTES / 4 * 3 - 8 * MIB;
/// Room for two images of that catalogue and the rest of the process, and
/// less than three images.
const VACUUM_LIMIT_BYTES: u64 = 3 * IN_MEMORY_CATALOGUE_BYTES - 40 * MIB;
const RETAINED_MANIFESTS: u64 = 1_280;
/// The manifests' own bytes: holding them all does not fit.
const REISSUE_LIMIT_BYTES: u64 = RETAINED_MANIFESTS * ROW_BYTES;

/// Runs the ignored test `child` of this module alone in a new process;
/// returns that process's peak resident set.
fn peak_of(child: &str) -> u64 {
    let module = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, rest)| rest);
    let test_binary = std::env::current_exe().expect("test binary");
    // The Mac measures the child with time(1); Linux reads the child's own
    // high-water mark, which it prints.
    let mut command = if cfg!(target_os = "macos") {
        let mut command = std::process::Command::new("/usr/bin/time");
        command.arg("-l").arg(&test_binary);
        command
    } else {
        std::process::Command::new(&test_binary)
    };
    let output = command
        .args([
            "--exact",
            &format!("{module}::{child}"),
            "--ignored",
            "--test-threads=1",
            "--nocapture",
        ])
        .output()
        .expect("child run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{child} failed:\n{stdout}\n{stderr}"
    );
    let peak = if cfg!(target_os = "macos") {
        super::uncapped_members::peak_resident_bytes(&stderr)
    } else {
        stdout.lines().find_map(|line| {
            let (_, value) = line.split_once("PEAK_RESIDENT_BYTES=")?;
            value.trim().parse().ok()
        })
    }
    .expect("the child's peak resident set");
    assert!(peak > 0, "the peak was measured");
    println!("{child}: peak {} MiB", peak / MIB);
    peak
}

fn print_peak() {
    println!("PEAK_RESIDENT_BYTES={}", super::large_catalogues::peak_resident_bytes());
}

#[test]
fn vacuuming_the_in_memory_catalogue_holds_two_images_not_three() {
    let peak = peak_of("vacuum_child");
    assert!(
        peak < VACUUM_LIMIT_BYTES,
        "peak {peak} bytes is above {VACUUM_LIMIT_BYTES}"
    );
}

#[test]
#[ignore = "run in its own process by vacuuming_the_in_memory_catalogue_holds_two_images_not_three"]
fn vacuum_child() {
    clear_hook();
    let (_temporary, store) = create_fixture();
    let rows = i64::try_from(IN_MEMORY_CATALOGUE_BYTES / ROW_BYTES).unwrap();
    {
        let connection = store.open().unwrap();
        connection
            .execute_batch("CREATE TABLE memory_peak_rows(id INTEGER PRIMARY KEY, body BLOB NOT NULL);")
            .unwrap();
        let mut written = 0;
        while written < rows {
            let batch = 256_i64.min(rows - written);
            connection
                .execute(
                    "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
                     INSERT INTO memory_peak_rows(body) SELECT randomblob(?2) FROM n",
                    params![batch, i64::try_from(ROW_BYTES).unwrap() - 512],
                )
                .unwrap();
            written += batch;
        }
    }
    let copy = copy_catalogue_into_memory(&store, &Arc::default()).expect("in-memory copy");
    vacuum_sealed_catalogue(&copy).expect("vacuum");
    let kept: i64 = copy
        .query_row("SELECT COUNT(*) FROM memory_peak_rows", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, rows);
    print_peak();
}

#[test]
fn re_signing_a_restored_catalogue_does_not_hold_its_retained_manifests() {
    let peak = peak_of("reissue_child");
    assert!(
        peak < REISSUE_LIMIT_BYTES,
        "peak {peak} bytes is above {REISSUE_LIMIT_BYTES}"
    );
}

/// A backup's catalogue with over a thousand retained manifests, each padded to
/// the size of one that lists many packs, re-signed as a restore does it.
#[test]
#[ignore = "run in its own process by re_signing_a_restored_catalogue_does_not_hold_its_retained_manifests"]
fn reissue_child() {
    clear_hook();
    let (temporary, store) = create_fixture();
    publish_schema_22_fixture(&store);
    let backup = temporary.path().join("backup");
    create_data_backup(&store, &backup).expect("backup");
    let data = backup.join(DATA_DIRECTORY);

    let old_key = CursorKey::from_bytes([7; 32]);
    let schema = SchemaVersion { major: 1, minor: 0 };
    let (installation_id, account_id, vehicle_id) =
        (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let claims = |sequence| CursorClaims {
        protocol: PROTOCOL_V1,
        schema,
        installation_id,
        account_id,
        vehicle_id,
        generation: 1,
        sequence,
    };
    let mut catalogue = Connection::open(data.join("hub.sqlite")).expect("catalogue");
    let transaction = catalogue.transaction().expect("transaction");
    for sequence in 1..=RETAINED_MANIFESTS {
        let manifest = SyncManifest {
            protocol: PROTOCOL_V1,
            schema,
            installation_id,
            account_id,
            vehicle_id,
            generation: 1,
            snapshot_id: Uuid::from_u128(1_000 + u128::from(sequence)),
            mode: TransferMode::FullSnapshot,
            base_sequence: 0,
            head_sequence: sequence,
            chunk_count: 0,
            total_compressed_bytes: 0,
            total_uncompressed_bytes: 0,
            total_rows: 0,
            chunks: Vec::new(),
            terminal_cursor: OpaqueCursor::issue(&old_key, claims(sequence)).expect("cursor"),
        };
        let mut json = serde_json::to_vec(&manifest).expect("manifest");
        json.resize(usize::try_from(ROW_BYTES).unwrap(), b' ');
        transaction
            .execute(
                "INSERT INTO sync_manifests(snapshot_id, vehicle_id, head_sequence, manifest_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    manifest.snapshot_id.to_string(),
                    vehicle_id.to_string(),
                    i64::try_from(sequence).unwrap(),
                    json
                ],
            )
            .expect("retained manifest");
    }
    transaction.commit().expect("retained manifests");
    drop(catalogue);

    assert!(regenerate_cursor_key(&data).expect("re-signed"));
    let key = crate::legacy_owner_credentials::load_or_create_cursor_key(&data).expect("new key");
    let connection = open_immutable_catalogue(&data).expect("re-signed catalogue");
    for sequence in [1, RETAINED_MANIFESTS] {
        let json: Vec<u8> = connection
            .query_row(
                "SELECT manifest_json FROM sync_manifests WHERE vehicle_id = ?1 AND head_sequence = ?2",
                params![vehicle_id.to_string(), i64::try_from(sequence).unwrap()],
                |row| row.get(0),
            )
            .expect("retained manifest");
        let manifest: SyncManifest = serde_json::from_slice(&json).expect("manifest");
        assert_eq!(manifest.terminal_cursor.verify(&key).expect("new signature"), claims(sequence));
    }
    print_peak();
}
