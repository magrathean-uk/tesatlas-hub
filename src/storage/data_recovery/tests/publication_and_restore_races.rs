// SPDX-License-Identifier: AGPL-3.0-only

// M06-T15: repairs of REV-CX-M06-T10 findings 1 to 4, REV-CX-M06-T11
// findings 1 to 6 and REV2-CX-M06-T08 finding 6; round 2 adds
// REV2-CX-M06-T10 findings 2 and 11. Each test names its finding. Tests that drive a seam added by this task (a hook stage, the
// free-space seam or the delayed terminal mode change) fail on 543c512 by
// their assertions, because the seam is absent there and the guarded
// behaviour with it; the notes say which. Synthetic data in temporary
// directories only; no Keychain, no person, no window.

use std::{
    num::NonZeroUsize,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use serde_json::Value;

use super::*;
use crate::{
    data_recovery::{
        EncryptedBackupReport, EncryptedBackupRequest,
        archive_crypto::KdfParams,
        backup_admission::{VolumeTrust, test_seam},
        create_encrypted_backup,
        encrypted_backup::{HookAction, clear_hook, set_hook, write_test_archive},
        restore_encrypted_backup, space_seam, verify_encrypted_backup,
    },
    runtime::{
        backup_schedule::{BackupJob, BackupRunner, BackupScheduler, BackupSettings, refusal_from},
        operator::admission::OperatorRefusal,
    },
};

const PASSWORD: &str = "correct horse battery staple";
const TEST_KDF: KdfParams = KdfParams {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};
const INVALID_PUBLICATION: &str = "invalid_publication";
const ENCRYPTED_STAGING_PREFIX: &str = ".teslatlas-encrypted-restore-";
const SHARED_STAGING_PREFIX: &str = ".teslatlas-data-recovery-";

struct Hub {
    temporary: tempfile::TempDir,
    store: HubStore,
    destination: PathBuf,
}

fn hub(trust: VolumeTrust) -> Hub {
    clear_hook();
    space_seam::clear();
    test_seam::force(Some(trust));
    test_seam::on_acl_listing(None::<fn(&str)>);
    let (temporary, store) = create_fixture();
    publish_schema_22_fixture(&store);
    let destination = temporary.path().join("destination");
    fs::create_dir(&destination).expect("destination");
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).expect("private");
    Hub {
        temporary,
        store,
        destination,
    }
}

fn request(destination: &Path, keep: Option<usize>) -> EncryptedBackupRequest<'_> {
    let mut request = EncryptedBackupRequest::new(destination, PASSWORD);
    request.kdf = TEST_KDF;
    request.chunk_bytes = 4096;
    request.keep = keep.and_then(NonZeroUsize::new);
    request
}

impl Hub {
    fn backup(&self, keep: Option<usize>) -> Result<EncryptedBackupReport, DataRecoveryError> {
        create_encrypted_backup(&self.store, &request(&self.destination, keep))
    }

    /// A private folder for restore targets.
    fn restores(&self) -> PathBuf {
        let parent = self.temporary.path().join("restores");
        if !parent.exists() {
            fs::create_dir(&parent).expect("restore parent");
            fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).expect("private");
        }
        parent
    }
}

fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(3));
}

fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("listing")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != ".DS_Store" && !name.starts_with("._"))
        .collect();
    names.sort();
    names
}

fn names_with_prefix(directory: &Path, prefix: &str) -> Vec<String> {
    entries(directory)
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .collect()
}

/// Every regular file under `root`, never following a link.
fn regular_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(listing) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in listing {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                found.push(entry.path());
            }
        }
    }
    found
}

fn assert_invalid_publication(result: Result<EncryptedBackupReport, DataRecoveryError>) -> String {
    match result {
        Err(DataRecoveryError::InvalidBackup(message)) => {
            assert!(
                message.starts_with(INVALID_PUBLICATION),
                "an invalid publication names itself: {message}"
            );
            message
        }
        Err(other) => panic!("expected an invalid publication, got {other}"),
        Ok(report) => panic!(
            "a replaced publication was reported as a success: {}",
            report.path.display()
        ),
    }
}

fn generations(directory: &Path) -> Vec<PathBuf> {
    entries(directory)
        .into_iter()
        .filter(|name| name.starts_with("teslatlas-hub-backup-") && name.ends_with(".tlbk"))
        .map(|name| directory.join(name))
        .collect()
}

/// The path of a test of this module, as the harness names it.
fn this_module_test(name: &str) -> String {
    let module = module_path!();
    let module = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{module}::{name}")
}

// REV-CX-M06-T10 finding 1 ---------------------------------------------------

const SELECTION_CHILD: &str = "TESATLAS_M06_T15_SELECTION_CHILD";
/// Retained catalogue history: lineage manifest rows the selection skips,
/// each padded (JSON whitespace) to one MiB.
const HISTORY_ROWS: usize = 96;
const HISTORY_ROW_BYTES: usize = 1024 * 1024;
/// Far below the history's 96 MiB, far above one row and the page cache.
const SELECTION_GROWTH_LIMIT_BYTES: u64 = 40 * 1024 * 1024;

/// The child the parent measures: a catalogue with one current schema 2.2
/// snapshot and 96 MiB of retained history; `select` also runs the no-op
/// selection, `baseline` stops before it.
#[test]
fn data_recovery_m06_t15_child_noop_selection() {
    let Ok(mode) = std::env::var(SELECTION_CHILD) else {
        return;
    };
    let (_temporary, store) = create_fixture();
    publish_schema_22_fixture(&store);
    let lineage = publish_lineage_fixture(&store, &CursorKey::from_bytes([9; 32]));
    let mut padded = serde_json::to_vec(&lineage).expect("lineage manifest");
    padded.resize(HISTORY_ROW_BYTES, b' ');
    {
        let connection = Connection::open(store.database_path()).expect("live catalogue");
        for sequence in 0..HISTORY_ROWS {
            connection
                .execute(
                    "INSERT INTO sync_manifests(snapshot_id, vehicle_id, head_sequence, manifest_json)
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![
                        Uuid::new_v4().to_string(),
                        lineage.vehicle_id.to_string(),
                        sequence as i64,
                        padded.as_slice()
                    ],
                )
                .expect("history row");
        }
        connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .expect("checkpoint");
    }
    drop(padded);
    let data = store.database_path().parent().expect("data").to_path_buf();
    if mode == "select" {
        let pairs = current_schema_22_noop_pairs(&data).expect("the selection");
        assert_eq!(pairs.len(), 1, "one current schema 2.2 snapshot");
    }
    println!("M06T15_SELECTION_CHILD {mode}");
}

fn selection_child_peak(mode: &str) -> u64 {
    let flag = if cfg!(target_os = "macos") { "-l" } else { "-v" };
    let output = Command::new("/usr/bin/time")
        .arg(flag)
        .arg(std::env::current_exe().expect("test executable"))
        .args([
            "--exact",
            &this_module_test("data_recovery_m06_t15_child_noop_selection"),
            "--test-threads=1",
            "--nocapture",
        ])
        .env(SELECTION_CHILD, mode)
        .output()
        .expect("child run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains(&format!("M06T15_SELECTION_CHILD {mode}")),
        "child {mode} failed:\n{stdout}\n{stderr}"
    );
    super::uncapped_members::peak_resident_bytes(&stderr).expect("peak resident set")
}

/// Finding 1: the schema 2.2 no-op selection that backup and restore run
/// over the catalogue holds no retained history: the old selection
/// collected every manifest row (here 96 MiB) before choosing.
#[test]
fn data_recovery_m06_t15_noop_selection_holds_no_retained_history() {
    let baseline = selection_child_peak("baseline");
    let selecting = selection_child_peak("select");
    assert!(
        selecting < baseline + SELECTION_GROWTH_LIMIT_BYTES,
        "the selection grew the peak from {baseline} to {selecting} bytes over \
         {HISTORY_ROWS} retained rows of {HISTORY_ROW_BYTES} bytes"
    );
}

// REV-CX-M06-T10 finding 4 ---------------------------------------------------

/// Write `count` small packs into the live store and reference each from the
/// catalogue (`sync_packs`), as monthly packs of `snapshot_id`.
fn reference_synthetic_packs(store: &HubStore, snapshot_id: Uuid, count: usize) {
    let directory = store.packs_dir().join("sha256");
    fs::create_dir_all(&directory).expect("pack directory");
    let connection = Connection::open(store.database_path()).expect("live catalogue");
    let transaction = connection.unchecked_transaction().expect("transaction");
    for index in 0..count {
        let bytes = format!("m06-t15 referenced pack {index}").into_bytes();
        let digest = sha256_bytes_hex(&bytes);
        let path = directory.join(format!("{digest}.sqlite.zst"));
        fs::write(&path, &bytes).expect("synthetic pack");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("pack mode");
        transaction
            .execute(
                "INSERT INTO sync_packs(sha256, snapshot_id, ordinal, relative_path,
                     compressed_bytes, uncompressed_bytes)
                 VALUES (?1, ?2, ?3, ?4, ?5, 100)",
                rusqlite::params![
                    digest,
                    snapshot_id.to_string(),
                    index as i64 + 1,
                    format!("/v1/packs/sha256/{digest}.sqlite.zst"),
                    bytes.len() as i64
                ],
            )
            .expect("pack reference");
    }
    transaction.commit().expect("references");
}

/// Finding 4: a new plaintext directory backup above the old 4,096-member
/// ceiling is created (in the streamed directory format), verified and
/// restored; a damaged pack in it is still refused.
#[test]
fn data_recovery_m06_t15_plaintext_backup_above_the_listed_bound_verifies_and_restores() {
    let (temporary, store) = create_fixture();
    let (manifest, _) = publish_schema_22_fixture(&store);
    reference_synthetic_packs(&store, manifest.snapshot_id, 4_200);
    let backup = temporary.path().join("plaintext");
    let created = create_data_backup(&store, &backup).expect("no member bound");
    assert!(created.member_count > LISTED_FORMAT_MAX_MEMBERS, "{}", created.member_count);
    assert!(backup.join("backup-v5.json").exists(), "the streamed directory format");
    assert!(!backup.join("backup-v4.json").exists());

    let verified = verify_data_backup(&backup).expect("verify above the ceiling");
    assert_eq!(verified.member_count, created.member_count);
    assert_eq!(verified.total_bytes, created.total_bytes);

    let restored_path = temporary.path().join("restored");
    let restored = restore_data_backup(&backup, &restored_path).expect("restore above the ceiling");
    assert_eq!(restored.member_count, created.member_count);
    assert_eq!(
        fs::read_dir(restored_path.join("packs").join("sha256")).unwrap().count(),
        created.member_count - 2,
        "every pack is restored (the members less the catalogue and the no-op)"
    );
    let sample = b"m06-t15 referenced pack 4199".to_vec();
    let name = format!("{}.sqlite.zst", sha256_bytes_hex(&sample));
    assert_eq!(fs::read(restored_path.join("packs").join("sha256").join(&name)).unwrap(), sample);

    let damaged = backup.join("data").join("packs").join("sha256").join(&name);
    fs::write(&damaged, b"m06-t15 referenced pack 41990").unwrap();
    fs::set_permissions(&damaged, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(verify_data_backup(&backup).is_err(), "a damaged pack is refused");
}

// REV-CX-M06-T10 finding 3 ---------------------------------------------------

/// Catalogue one current schema 2.2 snapshot with its pack and no-op for each
/// of `count` new vehicles, beside the one `publish_schema_22_fixture` published
/// through the shipped path, whose manifest and no-op file mode they copy. They
/// are written directly, in one transaction and without flushes: thousands of
/// shipped publications take minutes, and the check is the backup of the result.
fn catalogue_schema_22_vehicles(store: &HubStore, count: usize) {
    let data = store.database_path().parent().expect("fixture data root");
    let cursor_key = crate::legacy_owner_credentials::load_or_create_cursor_key(data)
        .expect("fixture cursor key");
    let packs = store.packs_dir().join("sha256");
    let noops = store.packs_dir().join("noop");
    let noop_mode = fs::read_dir(&noops)
        .expect("no-op directory")
        .next()
        .expect("the fixture no-op")
        .expect("no-op entry")
        .metadata()
        .expect("no-op metadata")
        .permissions();
    let connection = Connection::open(store.database_path()).expect("live catalogue");
    let payload: Vec<u8> = connection
        .query_row("SELECT manifest_json FROM sync_manifests", [], |row| row.get(0))
        .expect("the fixture manifest");
    let template: SyncManifest = serde_json::from_slice(&payload).expect("fixture manifest");
    let transaction = connection.unchecked_transaction().expect("transaction");
    for index in 0..count {
        let bytes = format!("m06-t15 vehicle pack {index:0>100}").into_bytes();
        let digest = Sha256Digest::of_bytes(&bytes);
        let path = packs.join(format!("{digest}.sqlite.zst"));
        fs::write(&path, &bytes).expect("vehicle pack");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("pack mode");

        let mut binding = crate::updates_delivery::pinned_updates_binding();
        binding.vehicle_id = Uuid::new_v4();
        let mut manifest = template.clone();
        manifest.vehicle_id = binding.vehicle_id;
        manifest.snapshot_id = Uuid::new_v4();
        let pack = &mut manifest.chunks[0];
        pack.pack_id = Uuid::new_v4();
        pack.snapshot_id = manifest.snapshot_id;
        pack.sha256 = digest;
        pack.relative_path = TransportPack::canonical_relative_path(digest);
        pack.compressed_bytes = bytes.len() as u64;
        pack.uncompressed_bytes = bytes.len() as u64;
        manifest.total_compressed_bytes = bytes.len() as u64;
        manifest.total_uncompressed_bytes = bytes.len() as u64;
        let noop = crate::updates_delivery::sign_updates_schema_22_noop(
            &binding,
            manifest.snapshot_id,
            0,
            &digest.to_string(),
            &cursor_key,
        )
        .expect("vehicle no-op");
        manifest.terminal_cursor = noop.terminal_cursor.clone();
        manifest.validate().expect("vehicle manifest");

        let path = noops.join(format!("{}.{}.json", manifest.vehicle_id, manifest.snapshot_id));
        fs::write(&path, serde_json::to_vec(&noop).expect("no-op body")).expect("vehicle no-op file");
        fs::set_permissions(&path, noop_mode.clone()).expect("no-op mode");
        transaction
            .execute(
                "INSERT INTO sync_manifests(snapshot_id, vehicle_id, head_sequence, manifest_json)
                 VALUES (?1, ?2, 0, ?3)",
                rusqlite::params![
                    manifest.snapshot_id.to_string(),
                    manifest.vehicle_id.to_string(),
                    serde_json::to_vec(&manifest).expect("vehicle manifest body")
                ],
            )
            .expect("vehicle manifest row");
        let pack = &manifest.chunks[0];
        transaction
            .execute(
                "INSERT INTO sync_packs(sha256, snapshot_id, ordinal, relative_path,
                     compressed_bytes, uncompressed_bytes)
                 VALUES (?1, ?2, 0, ?3, ?4, ?5)",
                rusqlite::params![
                    digest.to_string(),
                    manifest.snapshot_id.to_string(),
                    pack.relative_path,
                    bytes.len() as i64,
                    pack.uncompressed_bytes as i64
                ],
            )
            .expect("vehicle pack row");
    }
    transaction.commit().expect("vehicle catalogue");
}

/// Finding 3: a bundle the producer accepts with more no-op members than
/// the old listed directory ceiling (4,112 entries) restores.
#[test]
fn data_recovery_m06_t15_more_noops_than_the_old_directory_ceiling_restore() {
    let hub = hub(VolumeTrust::Posix);
    catalogue_schema_22_vehicles(&hub.store, 4_112);
    let created = hub.backup(None).expect("the producer accepts the no-ops");
    verify_encrypted_backup(&created.path, PASSWORD).expect("verify");
    let restored_path = hub.restores().join("restored");
    restore_encrypted_backup(&created.path, PASSWORD, &restored_path)
        .expect("restore accepts what the producer accepts");
    assert_eq!(
        fs::read_dir(restored_path.join("packs").join("noop")).unwrap().count(),
        4_113,
        "every vehicle's no-op is restored"
    );
}

// REV-CX-M06-T10 finding 2 ---------------------------------------------------

/// A hand-made v5 bundle of `packs` tiny packs whose last record is damaged
/// (its path names another digest), with its payload bytes.
fn tiny_member_bundle(directory: &Path, packs: usize) -> (PathBuf, u64) {
    let mut members: Vec<(String, Vec<u8>)> = (0..packs)
        .map(|index| {
            let bytes = format!("t{index}").into_bytes();
            (format!("{PACK_DIRECTORY}/{}.sqlite.zst", sha256_bytes_hex(&bytes)), bytes)
        })
        .collect();
    members.sort();
    let last = members.last_mut().expect("a pack");
    last.0 = format!("{PACK_DIRECTORY}/{}.sqlite.zst", "f".repeat(64));
    members.insert(0, (CATALOGUE_MEMBER.to_owned(), b"not a catalogue".to_vec()));
    let payload_bytes: u64 = members.iter().map(|(_, bytes)| bytes.len() as u64).sum();
    let manifest = BackupManifest {
        kind: STREAMED_BACKUP_KIND.to_owned(),
        generation: Uuid::new_v4(),
        created_at_ms: 1_700_000_000_000,
        build: BUILD_VERSION.to_owned(),
        hub_schema: SCHEMA_VERSION,
        protocol: expected_protocol(),
        installation_id: Uuid::new_v4(),
        scope: BACKUP_SCOPE.to_owned(),
        excluded_host_state: excluded_host_state_strings(),
        members: Vec::new(),
        member_count: Some(members.len() as u64),
        payload_bytes: Some(payload_bytes),
    };
    let manifest_bytes = canonical_json(&manifest).expect("manifest");
    let records: Vec<(&str, &[u8])> = members
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let archive = write_test_archive(directory, PASSWORD, TEST_KDF, &manifest_bytes, &records, true)
        .expect("bundle");
    (archive, payload_bytes)
}

/// Finding 2: restore admission counts each member's allocation and
/// metadata: many tiny members, in a bundle damaged near its end, are
/// refused for space before anything is written; and the reserve kept while
/// streaming stops a restore whose space runs out midway.
#[test]
fn data_recovery_m06_t15_restore_admission_counts_member_overhead() {
    let hub = hub(VolumeTrust::Posix);
    let bundles = hub.temporary.path().join("bundles");
    fs::create_dir(&bundles).unwrap();
    fs::set_permissions(&bundles, fs::Permissions::from_mode(0o700)).unwrap();
    let (archive, payload_bytes) = tiny_member_bundle(&bundles, 2_000);
    let parent = hub.restores();

    // Enough for the payload and the old headroom, not for 2,001 files.
    let enough_for_bytes = staging_required_bytes(payload_bytes).unwrap() + 1024 * 1024;
    space_seam::set(move |_| Some(enough_for_bytes));
    let refused = restore_encrypted_backup(&archive, PASSWORD, &parent.join("low"));
    space_seam::clear();
    assert!(
        matches!(refused, Err(DataRecoveryError::InsufficientFreeSpace { .. })),
        "{refused:?}"
    );
    assert!(entries(&parent).is_empty(), "nothing was written: {:?}", entries(&parent));

    // Admitted, then the space goes while members are written.
    let mut calls = 0_u32;
    space_seam::set(move |_| {
        calls += 1;
        Some(if calls < 50 { u64::MAX / 4 } else { 1024 * 1024 })
    });
    let stopped = restore_encrypted_backup(&archive, PASSWORD, &parent.join("midway"));
    space_seam::clear();
    assert!(
        matches!(stopped, Err(DataRecoveryError::InsufficientFreeSpace { .. })),
        "the reserve stops the stream before its damaged end: {stopped:?}"
    );
    assert!(entries(&parent).is_empty(), "the staging went: {:?}", entries(&parent));
}

/// Write `count` small packs into the live store, each referenced.
fn write_live_packs(store: &HubStore, count: usize) {
    reference_packs(
        store,
        (0..count).map(|index| format!("m06-t15 live pack {index}").into_bytes()),
    );
}

fn pin_rows(store: &HubStore) -> i64 {
    store
        .open()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM backup_pack_pins", [], |row| row.get(0))
        .unwrap()
}

/// Finding 2: backup admission counts the archive's record headers and
/// authentication tags, and the pin rows on the live data volume, before
/// the partial file or any pin row is written.
#[test]
fn data_recovery_m06_t15_backup_admission_counts_archive_and_pin_overhead() {
    let hub = hub(VolumeTrust::Posix);
    write_live_packs(&hub.store, 2_000);
    let first = hub.backup(None).expect("a run with space");
    let before = entries(&hub.destination);
    tick();

    // The destination has the payload and the old headroom, not the
    // archive's per-member records and tags.
    let destination = hub.destination.canonicalize().unwrap();
    let enough_for_payload = staging_required_bytes(first.payload_bytes).unwrap() + 64 * 1024;
    space_seam::set(move |path| {
        (path.canonicalize().ok().as_deref() == Some(destination.as_path()))
            .then_some(enough_for_payload)
    });
    let refused = hub.backup(None);
    space_seam::clear();
    assert!(
        matches!(refused, Err(DataRecoveryError::InsufficientFreeSpace { .. })),
        "{refused:?}"
    );
    assert_eq!(entries(&hub.destination), before, "no partial was made");
    tick();

    // The live data volume has no room for the pin rows.
    let live = hub.store.database_path().parent().unwrap().canonicalize().unwrap();
    space_seam::set(move |path| {
        (path.canonicalize().ok().as_deref() == Some(live.as_path())).then_some(1024 * 1024)
    });
    let refused = hub.backup(None);
    space_seam::clear();
    assert!(
        matches!(refused, Err(DataRecoveryError::InsufficientFreeSpace { .. })),
        "{refused:?}"
    );
    assert_eq!(pin_rows(&hub.store), 0, "no pin row was written");
    assert_eq!(entries(&hub.destination), before, "nothing was written");
}

// REV-CX-M06-T11 finding 1 ---------------------------------------------------

/// Finding 1: on a destination that does not enforce ownership, a final
/// entry replaced after the read-back opened it, or changed in place with
/// the same length after its bytes were read, is an invalid publication.
#[test]
fn data_recovery_m06_t15_an_encryption_only_publication_is_bound_after_its_read() {
    let hub = hub(VolumeTrust::EncryptionOnly);
    let first = hub.backup(None).expect("first generation");
    tick();

    let stand_in = hub.temporary.path().join("stand-in");
    let mut replaced = false;
    set_hook(move |stage, path| {
        if stage == "confirm_member" && !replaced {
            replaced = true;
            let length = fs::metadata(path).unwrap().len();
            fs::write(&stand_in, vec![0x42_u8; length as usize]).unwrap();
            fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o600)).unwrap();
            fs::rename(&stand_in, path).unwrap();
        }
        HookAction::Continue
    });
    let result = hub.backup(None);
    clear_hook();
    assert_invalid_publication(result);
    tick();

    // Changed in place, same length, in bytes the read has passed.
    let mut calls = 0_u32;
    set_hook(move |stage, path| {
        if stage == "confirm_member" {
            calls += 1;
            if calls == 3 {
                use std::os::unix::fs::FileExt;
                let file = fs::OpenOptions::new().write(true).open(path).unwrap();
                file.write_at(&[0_u8; 32], 0).unwrap();
            }
        }
        HookAction::Continue
    });
    let result = hub.backup(None);
    clear_hook();
    assert_invalid_publication(result);
    verify_encrypted_backup(&first.path, PASSWORD).expect("the last good generation stays");
    let clean = hub.backup(None).expect("a clean run still succeeds there");
    verify_encrypted_backup(&clean.path, PASSWORD).expect("newest verifies");
}

// REV-CX-M06-T11 finding 3 ---------------------------------------------------

/// Finding 3: with keep = 1, a newest generation damaged while rotation
/// reads the candidate keeps the candidate: the previous good generation
/// still verifies, and the error says nothing older was removed.
#[test]
fn data_recovery_m06_t15_retention_keeps_the_previous_generation_when_the_newest_breaks() {
    let hub = hub(VolumeTrust::Posix);
    let first = hub.backup(None).expect("first generation");
    tick();
    let destination = hub.destination.clone();
    let first_path = first.path.clone();
    set_hook(move |stage, _| {
        if stage == "rotate_remove" {
            let newest = generations(&destination)
                .into_iter()
                .find(|path| *path != first_path)
                .expect("the newest generation");
            let file = fs::OpenOptions::new().write(true).open(&newest).unwrap();
            let length = file.metadata().unwrap().len();
            file.set_len(length / 2).unwrap();
        }
        HookAction::Continue
    });
    let result = hub.backup(Some(1));
    clear_hook();
    let message = assert_invalid_publication(result);
    assert!(message.contains("nothing older was removed"), "{message}");
    verify_encrypted_backup(&first.path, PASSWORD).expect("the previous generation survives");
}

// REV-CX-M06-T11 finding 6 ---------------------------------------------------

/// The schedule's runner, as the service's, with the test password cost.
struct TestRunner {
    store: HubStore,
}

impl BackupRunner for TestRunner {
    fn run(&self, job: &BackupJob) -> Result<Value, OperatorRefusal> {
        let mut request = request(&job.destination, job.keep.map(NonZeroUsize::get));
        request.cancel = Some(Arc::clone(&job.cancel));
        let report = create_encrypted_backup(&self.store, &request)
            .map_err(|error| refusal_from(&error, None))?;
        Ok(serde_json::to_value(&report).unwrap())
    }
}

/// Finding 6: cancellation is observed while the published file is read
/// back: the run is not a success and nothing older is removed; the
/// schedule's `stop` during the read-back ends the run and frees its
/// single-run slot.
#[test]
fn data_recovery_m06_t15_cancellation_reaches_the_publication_read_back() {
    let hub = hub(VolumeTrust::Posix);
    let first = hub.backup(None).expect("first generation");
    tick();

    let flag = Arc::new(AtomicBool::new(false));
    let raised = Arc::clone(&flag);
    set_hook(move |stage, _| {
        if stage == "confirm_member" {
            raised.store(true, Ordering::SeqCst);
        }
        HookAction::Continue
    });
    let mut cancelled_request = request(&hub.destination, Some(1));
    cancelled_request.cancel = Some(flag);
    let cancelled = create_encrypted_backup(&hub.store, &cancelled_request);
    clear_hook();
    assert!(matches!(cancelled, Err(DataRecoveryError::Cancelled)), "{cancelled:?}");
    verify_encrypted_backup(&first.path, PASSWORD).expect("nothing older was removed");
    tick();

    let settings = BackupSettings {
        enabled: false,
        destination: Some(hub.destination.clone()),
        password: Some(crate::runtime::backup_schedule::PasswordSource::File(hub.temporary.path().join("unused-password"))),
        interval_ms: 3_600_000,
        keep: NonZeroUsize::new(1),
        retry_ms: 60_000,
        startup_delay_ms: 0,
        scratch: Default::default(),
    };
    let schedule = Arc::new(
        BackupScheduler::start(
            settings,
            Arc::new(TestRunner {
                store: hub.store.clone(),
            }),
            hub.temporary.path().join("schedule-state.json"),
            Box::new(|| false),
        )
        .expect("schedule"),
    );
    let stopping = Arc::clone(&schedule);
    let mut stopped = false;
    set_hook(move |stage, _| {
        if stage == "confirm_member" && !stopped {
            stopped = true;
            stopping.stop();
        }
        HookAction::Continue
    });
    let refused = schedule.run_now(None, None);
    clear_hook();
    assert!(refused.is_err(), "a run stopped in its read-back is not a success");
    assert_eq!(schedule.last().last_success_ms, None);
    assert_eq!(schedule.status()["running"], Value::Bool(false), "the slot is free");
    verify_encrypted_backup(&first.path, PASSWORD).expect("nothing older was removed");
}

// REV-CX-M06-T11 findings 2, 4 and 5 ------------------------------------------

fn only_child_with_prefix(directory: &Path, prefix: &str) -> PathBuf {
    let names = names_with_prefix(directory, prefix);
    assert_eq!(names.len(), 1, "{names:?}");
    directory.join(&names[0])
}

/// A decoy with the staging tree's shape, where misdirected writes would land.
fn make_decoy_tree(root: &Path) {
    for directory in [
        root.to_path_buf(),
        root.join("data"),
        root.join("data").join("packs"),
        root.join("data").join("packs").join("sha256"),
        root.join("data").join("packs").join("noop"),
    ] {
        fs::create_dir_all(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    }
}

fn assert_restored(path: &Path, expected_members: usize) {
    let store = HubStore::open_immutable_read_only(path).expect("the restored catalogue opens");
    store.catalogue_check().expect("the restored catalogue checks");
    let packs = fs::read_dir(path.join("packs").join("sha256")).unwrap().count();
    assert_eq!(packs + 2, expected_members, "every member is restored");
}

/// Finding 2: the staging container moved and replaced by a decoy during
/// extraction: every later member still lands in the held tree, never in the
/// decoy; the moved tree is then refused before any phase that reaches it by
/// its path, and removed through its descriptor.
#[test]
fn data_recovery_m06_t15_staging_root_swap_during_extraction_cannot_redirect_writes() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let swap_parent = parent.clone();
    let mut members = 0_u32;
    set_hook(move |stage, _| {
        if stage == "restore_member" {
            members += 1;
            if members == 2 {
                let container = only_child_with_prefix(&swap_parent, ENCRYPTED_STAGING_PREFIX);
                fs::rename(&container, swap_parent.join("moved-staging")).unwrap();
                make_decoy_tree(&container);
            }
        }
        HookAction::Continue
    });
    let restored = parent.join("restored");
    let result = restore_encrypted_backup(&good.path, PASSWORD, &restored);
    clear_hook();
    let error = result.expect_err("a moved staging tree is not used by its path");
    assert!(error.to_string().contains("moved"), "{error}");
    assert!(!restored.exists(), "nothing was published");
    let decoy = only_child_with_prefix(&parent, ENCRYPTED_STAGING_PREFIX);
    assert!(regular_files(&decoy).is_empty(), "the decoy received nothing");
    assert!(regular_files(&parent.join("moved-staging")).is_empty(), "no plaintext stays behind");
}

/// Finding 2: the restore's folder moved away (an ancestor swap) during
/// extraction: nothing is written into the decoy that took its path, the
/// restore is refused before publication, and no plaintext stays in either.
#[test]
fn data_recovery_m06_t15_ancestor_swap_during_extraction_publishes_nothing() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let moved = hub.temporary.path().join("restores-moved");
    let (swap_parent, swap_moved) = (parent.clone(), moved.clone());
    let mut members = 0_u32;
    set_hook(move |stage, _| {
        if stage == "restore_member" {
            members += 1;
            if members == 2 {
                let container = only_child_with_prefix(&swap_parent, ENCRYPTED_STAGING_PREFIX);
                let name = container.file_name().unwrap().to_owned();
                fs::rename(&swap_parent, &swap_moved).unwrap();
                fs::create_dir(&swap_parent).unwrap();
                fs::set_permissions(&swap_parent, fs::Permissions::from_mode(0o700)).unwrap();
                make_decoy_tree(&swap_parent.join(name));
            }
        }
        HookAction::Continue
    });
    let result = restore_encrypted_backup(&good.path, PASSWORD, &parent.join("restored"));
    clear_hook();
    let error = result.expect_err("a moved folder is not published into");
    assert!(error.to_string().contains("moved"), "{error}");
    assert!(regular_files(&parent).is_empty(), "the decoy received nothing");
    assert!(regular_files(&moved).is_empty(), "no plaintext stays behind");
}

/// Finding 2: the container moved and replaced just before publication:
/// the decoy is never published, and the held tree is removed.
#[test]
fn data_recovery_m06_t15_staging_root_swap_before_publication_publishes_no_decoy() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let swap_parent = parent.clone();
    set_hook(move |stage, _| {
        if stage == "restore_before_publish" {
            let container = only_child_with_prefix(&swap_parent, ENCRYPTED_STAGING_PREFIX);
            fs::rename(&container, swap_parent.join("moved-staging")).unwrap();
            make_decoy_tree(&container);
            fs::write(container.join("data").join("decoy-marker"), b"decoy").unwrap();
        }
        HookAction::Continue
    });
    let restored = parent.join("restored");
    let result = restore_encrypted_backup(&good.path, PASSWORD, &restored);
    clear_hook();
    let error = result.expect_err("a moved staging tree is not published");
    assert!(error.to_string().contains("moved"), "{error}");
    assert!(!restored.exists(), "neither the decoy nor anything else was published");
    let decoy = only_child_with_prefix(&parent, ENCRYPTED_STAGING_PREFIX);
    assert!(decoy.join("data").join("decoy-marker").exists(), "the decoy is left alone");
    assert!(regular_files(&parent.join("moved-staging")).is_empty(), "no plaintext stays behind");
}

/// An abandoned staging directory named `name`, holding plaintext.
fn leftover(parent: &Path, name: &str) -> PathBuf {
    let path = parent.join(name);
    make_decoy_tree(&path);
    fs::write(path.join("data").join("hub.sqlite"), b"abandoned plaintext").unwrap();
    path
}

/// Another run leaves existing stages alone, including active ones and
/// entries under older shared names.
#[test]
fn data_recovery_m06_t15_shared_staging_and_active_restores_stay() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let legacy = leftover(&parent, &format!("{SHARED_STAGING_PREFIX}{}.staging", Uuid::new_v4()));
    let active_directory_restore = StagingDirectory::create(
        crate::data_recovery::backup_admission::admit_plaintext_destination(&parent).unwrap(),
    )
    .expect("active directory backup");
    fs::write(active_directory_restore.path.join("in-progress"), b"active").unwrap();
    let active_encrypted = leftover(
        &parent,
        &format!("{ENCRYPTED_STAGING_PREFIX}{}.staging", Uuid::new_v4()),
    );
    let held = fs::File::open(&active_encrypted).unwrap();
    rustix::fs::flock(&held, rustix::fs::FlockOperation::NonBlockingLockExclusive).unwrap();

    restore_encrypted_backup(&good.path, PASSWORD, &parent.join("restored")).expect("restore");
    assert!(legacy.join("data").join("hub.sqlite").exists(), "the shared name is preserved");
    assert!(active_directory_restore.path.join("in-progress").exists(), "active backup kept");
    assert!(active_encrypted.join("data").join("hub.sqlite").exists(), "active restore kept");
    drop(held);
}

/// Refusal after the manifest and at least one member leaves pre-existing
/// entries byte-for-byte intact and discards the stage made by this call.
#[test]
fn data_recovery_restore_cleanup_preserves_existing_output_on_refusal() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let abandoned =
        leftover(&parent, &format!("{ENCRYPTED_STAGING_PREFIX}{}.staging", Uuid::new_v4()));
    let existing = entries(&parent);
    let target = parent.join("restored");

    let refused = restore_encrypted_backup(&good.path, "not the password", &target);
    assert!(matches!(refused, Err(DataRecoveryError::WrongPassword)), "{refused:?}");
    assert_eq!(entries(&parent), existing);

    let mut members = 0;
    set_hook(move |stage, _| {
        if stage == "restore_member" {
            members += 1;
            if members == 2 {
                return HookAction::Fail(io::ErrorKind::UnexpectedEof);
            }
        }
        HookAction::Continue
    });
    let refused = restore_encrypted_backup(&good.path, PASSWORD, &target);
    clear_hook();
    assert!(
        matches!(refused, Err(DataRecoveryError::Io { source, .. })
            if source.kind() == io::ErrorKind::UnexpectedEof)
    );
    assert_eq!(entries(&parent), existing, "only this run's staging went");
    assert_eq!(
        fs::read(abandoned.join("data/hub.sqlite")).unwrap(),
        b"abandoned plaintext"
    );
}

/// A successful restore and a subsequent plaintext backup both keep
/// historical output and directories whose names and shape match staging.
#[test]
fn data_recovery_restore_cleanup_retains_historical_output_and_matching_directories() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let completed = parent.join("backup");
    create_data_backup(&hub.store, &completed).expect("completed directory backup");
    let historical = parent.join(format!("{SHARED_STAGING_PREFIX}{}.staging", Uuid::new_v4()));
    fs::rename(&completed, &historical).unwrap();
    let catalogue = historical.join("data/hub.sqlite");
    let original = fs::read(&catalogue).unwrap();

    let restored = parent.join("restored-store");
    restore_data_backup(&historical, &restored).expect("restore historical directory backup");
    let historical_store = parent.join(format!("{ENCRYPTED_STAGING_PREFIX}{}.staging", Uuid::new_v4()));
    fs::rename(&restored, &historical_store).unwrap();
    let restored_catalogue = historical_store.join("hub.sqlite");
    let restored_bytes = fs::read(&restored_catalogue).unwrap();
    let matching =
        leftover(&parent, &format!("{ENCRYPTED_STAGING_PREFIX}{}.staging", Uuid::new_v4()));

    restore_encrypted_backup(&good.path, PASSWORD, &restored).expect("restore encrypted backup");
    create_data_backup(&hub.store, &completed).expect("another completed directory backup");
    verify_data_backup(&historical).expect("historical generation still verifies");
    assert_eq!(fs::read(catalogue).unwrap(), original);
    assert_eq!(fs::read(restored_catalogue).unwrap(), restored_bytes);
    assert_eq!(fs::read(matching.join("data/hub.sqlite")).unwrap(), b"abandoned plaintext");
    assert_restored(&restored, good.member_count);
}

/// Reserved staging names cannot be chosen as output.
#[test]
fn data_recovery_restore_refuses_a_reserved_staging_name_as_destination() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    for name in [
        format!("{ENCRYPTED_STAGING_PREFIX}{}.staging", Uuid::new_v4()),
        format!("{SHARED_STAGING_PREFIX}{}.staging", Uuid::new_v4()),
        format!(".teslatlas-restore-sweep-{}", Uuid::new_v4()),
    ] {
        let target = parent.join(&name);
        let refused = restore_encrypted_backup(&good.path, PASSWORD, &target);
        assert!(matches!(refused, Err(DataRecoveryError::InvalidBackup(_))), "{name}: {refused:?}");
        assert!(!target.exists(), "{name}: nothing published");
        let backup = create_data_backup(&hub.store, &target);
        assert!(matches!(backup, Err(DataRecoveryError::InvalidBackup(_))), "{name}: {backup:?}");
        assert!(!target.exists(), "{name}: no backup published");
    }
}

/// A restore writes plaintext, so a folder on a volume that does not enforce
/// ownership is refused before anything is written there.
#[test]
fn data_recovery_restore_refuses_an_ownership_ignoring_volume_before_writing() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let parent = hub.restores();
    let directory_backup = hub.destination.join("legacy-directory");
    create_data_backup(&hub.store, &directory_backup).expect("directory backup");
    test_seam::force(Some(VolumeTrust::EncryptionOnly));
    let encrypted = restore_encrypted_backup(&good.path, PASSWORD, &parent.join("encrypted"));
    let directory = restore_data_backup(&directory_backup, &parent.join("directory"));
    let backup = create_data_backup(&hub.store, &parent.join("backup"));
    test_seam::force(Some(VolumeTrust::Posix));
    for result in [encrypted, directory, backup] {
        assert!(
            matches!(result, Err(DataRecoveryError::InvalidBackup(ref message))
                if message.contains("does not enforce ownership")),
            "{result:?}"
        );
    }
    assert_eq!(entries(&parent), Vec::<String>::new(), "nothing was written");
}

#[cfg(target_os = "macos")]
fn add_inherited_read_acl(path: &Path) {
    let status = Command::new("/bin/chmod")
        .arg("+a")
        .arg("group:everyone allow list,search,readattr,file_inherit,directory_inherit")
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success(), "cannot set an ACL on {}", path.display());
}

/// A folder private by its mode whose access control list passes read access
/// to new entries is refused by both restore formats before any plaintext
/// is written.
#[cfg(target_os = "macos")]
#[test]
fn data_recovery_restore_refuses_a_folder_whose_acl_reaches_restored_data() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let backups = hub.temporary.path().join("directory-backups");
    fs::create_dir(&backups).unwrap();
    fs::set_permissions(&backups, fs::Permissions::from_mode(0o700)).unwrap();
    let directory_backup = backups.join("generation");
    create_data_backup(&hub.store, &directory_backup).expect("directory backup");

    let parent = hub.restores();
    add_inherited_read_acl(&parent);
    let encrypted_target = parent.join("encrypted");
    let refused = restore_encrypted_backup(&good.path, PASSWORD, &encrypted_target);
    assert!(matches!(refused, Err(DataRecoveryError::InvalidBackup(_))), "{refused:?}");
    let directory_target = parent.join("directory");
    let refused = restore_data_backup(&directory_backup, &directory_target);
    assert!(matches!(refused, Err(DataRecoveryError::InvalidBackup(_))), "{refused:?}");
    assert_eq!(entries(&parent), Vec::<String>::new(), "nothing was written");
}

/// A synthetic refusal at publication follows the shared cleanup path in
/// both formats. Only the stage owned by the failing restore is discarded.
#[test]
fn data_recovery_restore_disposes_only_its_stage_when_publication_is_refused() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let directory_backup = hub.destination.join("legacy-directory");
    create_data_backup(&hub.store, &directory_backup).expect("directory backup");
    let parent = hub.restores();
    let existing = parent.join("existing");
    fs::write(&existing, b"unchanged").unwrap();
    let target = parent.join("restored");

    set_hook(|stage, _| {
        if stage == "restore_before_publish" {
            HookAction::Fail(io::ErrorKind::PermissionDenied)
        } else {
            HookAction::Continue
        }
    });
    let directory = restore_data_backup(&directory_backup, &target);
    let encrypted = restore_encrypted_backup(&good.path, PASSWORD, &target);
    clear_hook();
    for result in [directory, encrypted] {
        assert!(
            matches!(result, Err(DataRecoveryError::Io { source, .. })
                if source.kind() == io::ErrorKind::PermissionDenied)
        );
    }
    assert_eq!(entries(&parent), vec!["existing".to_owned()]);
    assert_eq!(fs::read(existing).unwrap(), b"unchanged");
}

/// Both formats publish the inode that held the private staged payload.
#[test]
fn data_recovery_restore_publishes_its_private_staged_tree() {
    let hub = hub(VolumeTrust::Posix);
    let good = hub.backup(None).expect("good generation");
    let directory_backup = hub.destination.join("legacy-directory");
    create_data_backup(&hub.store, &directory_backup).expect("directory backup");
    let streamed_backup = hub.destination.join("streamed-directory");
    let stage = StagingDirectory::create(
        crate::data_recovery::backup_admission::admit_plaintext_destination(&hub.destination)
            .unwrap(),
    )
    .unwrap();
    let payload = stage.path.join(DATA_DIRECTORY);
    hub.store.begin_backup_snapshot().unwrap().copy_to(&payload).unwrap();
    seal_backup_payload(&payload).unwrap();
    protect_payload_tree(&payload).unwrap();
    streamed_directory::publish_streamed_directory(
        stage,
        &streamed_backup,
        &payload,
        hub.store.installation_id().unwrap(),
    )
    .unwrap();
    let parent = hub.restores();

    let staged = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = std::rc::Rc::clone(&staged);
    set_hook(move |stage, container| {
        if stage == "restore_before_publish" {
            let root = container.join("data");
            let directory = fs::metadata(&root).unwrap();
            let catalogue = fs::metadata(root.join("hub.sqlite")).unwrap();
            assert_eq!(permission_mode(&directory), PRIVATE_DIRECTORY_MODE);
            assert_eq!(permission_mode(&catalogue), PRIVATE_FILE_MODE);
            assert_eq!(catalogue.uid(), directory.uid());
            seen.set(Some((directory.dev(), directory.ino(), directory.uid())));
        }
        HookAction::Continue
    });

    let assert_published = |target| {
        let output = fs::metadata(target).unwrap();
        assert_eq!(staged.take(), Some((output.dev(), output.ino(), output.uid())));
    };
    for (name, source) in [("listed", directory_backup), ("streamed", streamed_backup)] {
        let target = parent.join(name);
        restore_data_backup(&source, &target).expect("directory restore");
        assert_published(target);
    }

    let encrypted_target = parent.join("encrypted");
    restore_encrypted_backup(&good.path, PASSWORD, &encrypted_target).expect("encrypted restore");
    clear_hook();
    assert_published(encrypted_target);
    assert_eq!(entries(&parent), vec!["encrypted", "listed", "streamed"]);
}

// REV2-CX-M06-T08 finding 6 --------------------------------------------------

/// Runs the child, waits past the delayed mode change, then shows the
/// terminal settings and lets the next reader read one line.
#[cfg(target_os = "macos")]
const RACE_SHELL: &str = "\"$@\"; status=$?; sleep 3; printf '\\nCHILD-STATUS %s\\n' \"$status\"; \
    /bin/stty -a; printf 'NEXT-READ\\n'; IFS= read -r line; printf 'NEXT-LINE[%s]\\n' \"$line\"";

/// The child: its prompt's mode change is slow, and SIGTERM arrives while it
/// is pending. Outside the harness it does nothing.
#[test]
fn data_recovery_m06_t15_pty_child_racing_activation() {
    let Ok(_scenario) = std::env::var(super::recovery_password_prompt::PTY_SCENARIO) else {
        return;
    };
    crate::data_recovery::recovery_password::test_seam::race_activation_with_termination(
        std::time::Duration::from_millis(1_000),
    );
    super::recovery_password_prompt::pty_child_report(crate::data_recovery::read_recovery_password(false));
}

/// Carried finding 6: a termination signal while the hidden-typing mode is
/// being switched on waits for that change and then restores the terminal;
/// the change can never land after the restoration.
#[cfg(target_os = "macos")]
#[test]
fn data_recovery_m06_t15_pty_termination_during_activation_restores_the_terminal() {
    let mut pty = super::recovery_password_prompt::Pty::start_with_shell(
        "publication_and_restore_races::data_recovery_m06_t15_pty_child_racing_activation",
        "single",
        RACE_SHELL,
    );
    let Some(status) = pty.line_after("CHILD-STATUS ") else {
        pty.fail("the child did not end");
    };
    assert_eq!(status, "143", "ended by SIGTERM");
    let shown = super::recovery_password_prompt::finish_with_next_line(pty);
    super::recovery_password_prompt::assert_terminal_restored(&shown);
}

// REV2-CX-M06-T10 finding 11 -------------------------------------------------

/// The child: SIGTERM is handled after its prompt has read the terminal
/// settings and before the prompt takes its lock; the signal thread then
/// waits a second before it ends the process. Outside the harness it does
/// nothing.
#[test]
fn data_recovery_m06_t15_pty_child_signalled_before_activation() {
    let Ok(_scenario) = std::env::var(super::recovery_password_prompt::PTY_SCENARIO) else {
        return;
    };
    crate::data_recovery::recovery_password::test_seam::race_termination_before_activation_lock(
        std::time::Duration::from_millis(1_000),
    );
    super::recovery_password_prompt::pty_child_report(crate::data_recovery::read_recovery_password(false));
}

/// Finding 11: a termination signal handled just before the prompt takes its
/// lock keeps that lock until the process has ended, so the prompt cannot
/// switch the hidden-typing mode on in the moment before the exit. Fails
/// when the signal thread releases the lock before it exits: the prompt then
/// turns echo off and the process ends with the terminal changed.
#[cfg(target_os = "macos")]
#[test]
fn data_recovery_m06_t15_pty_signal_before_activation_keeps_the_terminal() {
    let mut pty = super::recovery_password_prompt::Pty::start_with_shell(
        "publication_and_restore_races::data_recovery_m06_t15_pty_child_signalled_before_activation",
        "single",
        RACE_SHELL,
    );
    let Some(status) = pty.line_after("CHILD-STATUS ") else {
        pty.fail("the child did not end");
    };
    assert_eq!(status, "143", "ended by SIGTERM");
    let shown = super::recovery_password_prompt::finish_with_next_line(pty);
    super::recovery_password_prompt::assert_terminal_restored(&shown);
}

// REV2-CX-M06-T10 finding 2 --------------------------------------------------
//
// The bar (DEC-128): a volume that fills part-way through a run makes the
// run fail, reported as an error and never as a success, and leaves the
// previous good backup and the live data as they were. The space seam's
// `fill_after` gives the volume a fixed room left: a write that crosses it is
// short and every later one fails with ENOSPC, while free-space answers stay
// as the volume gives them, so each run is admitted first.

fn enospc() -> Option<i32> {
    Some(rustix::io::Errno::NOSPC.raw_os_error())
}

/// What a failed run must leave as it was: the installation, every live pack
/// file with its bytes, every pack reference, and a catalogue that checks,
/// with no backup pin and a free publication gate.
fn live_state(store: &HubStore) -> (Uuid, Vec<(PathBuf, Vec<u8>)>, Vec<String>) {
    store.catalogue_check().expect("the live catalogue checks");
    let connection = store.open().expect("live catalogue");
    assert!(
        crate::data_recovery::encrypted_backup::live_backup_pack_pins(&connection, 0)
            .expect("pins")
            .is_empty(),
        "no backup pin is left"
    );
    let references = connection
        .prepare("SELECT sha256 || ':' || snapshot_id || ':' || ordinal FROM sync_packs ORDER BY 1")
        .expect("references")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("references")
        .collect::<Result<Vec<_>, _>>()
        .expect("references");
    drop(store.try_acquire_publication_gate().expect("the publication gate is free"));
    let mut packs: Vec<(PathBuf, Vec<u8>)> = regular_files(store.packs_dir())
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).expect("live pack");
            (path, bytes)
        })
        .collect();
    packs.sort();
    (store.installation_id().expect("installation"), packs, references)
}

/// One large referenced pack in the live store; its file name.
fn reference_large_pack(store: &HubStore, bytes: usize) -> String {
    let content: Vec<u8> = (0..bytes).map(|index| (index * 31 % 251) as u8).collect();
    let digest = sha256_bytes_hex(&content);
    let name = format!("{digest}.sqlite.zst");
    let directory = store.packs_dir().join("sha256");
    let path = directory.join(&name);
    fs::write(&path, &content).expect("large pack");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("pack mode");
    let connection = Connection::open(store.database_path()).expect("live catalogue");
    let snapshot_id: String = connection
        .query_row("SELECT snapshot_id FROM sync_packs LIMIT 1", [], |row| row.get(0))
        .expect("a published snapshot");
    connection
        .execute(
            "INSERT INTO sync_packs(sha256, snapshot_id, ordinal, relative_path,
                 compressed_bytes, uncompressed_bytes)
             VALUES (?1, ?2, 1000000, ?3, ?4, ?4)",
            rusqlite::params![
                digest,
                snapshot_id,
                format!("/v1/packs/sha256/{name}"),
                bytes as i64
            ],
        )
        .expect("large pack reference");
    name
}

/// Finding 2, encrypted: the volume fills part-way through the archive of a
/// backup, and part-way through one large member of a restore. Each run
/// fails with an error; the previous good generation is the only one left
/// and still verifies, the live data are as they were, nothing is published
/// at the restore target and no staging is left. With room again, the good
/// generation restores.
#[test]
fn data_recovery_m06_t15_a_volume_filling_partway_fails_encrypted_runs_safely() {
    // Two stream buffers, so room can run out between two writes of the member.
    const LARGE: usize = 2 * 1024 * 1024;
    let hub = hub(VolumeTrust::Posix);
    let large = reference_large_pack(&hub.store, LARGE);
    let good = hub.backup(Some(1)).expect("the good generation");
    let before = live_state(&hub.store);
    let kept = entries(&hub.destination);

    // Backup: room for half the archive.
    tick();
    space_seam::fill_after(Some(good.archive_bytes / 2));
    let failed = hub.backup(Some(1));
    let filled = space_seam::filled();
    space_seam::clear();
    assert!(
        matches!(failed, Err(DataRecoveryError::DestinationFull { .. })),
        "a full destination fails the backup: {failed:?}"
    );
    assert!(filled, "the volume filled part-way through the archive");
    assert_eq!(entries(&hub.destination), kept, "no partial is left beside the good generation");
    assert_eq!(
        generations(&hub.destination).len(),
        1,
        "the good generation is the only one: {kept:?}"
    );
    verify_encrypted_backup(&good.path, PASSWORD).expect("the good generation verifies");
    assert_eq!(live_state(&hub.store), before, "the live data are as they were");

    // Restore: room runs out halfway through the large member (everything
    // else in the bundle is far smaller than half of it).
    let parent = hub.restores();
    let target = parent.join("restored");
    space_seam::fill_after(Some(good.payload_bytes - LARGE as u64 / 2));
    let failed = restore_encrypted_backup(&good.path, PASSWORD, &target);
    let filled = space_seam::filled();
    space_seam::clear();
    match &failed {
        Err(DataRecoveryError::Io { path, source, .. }) => {
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some(large.as_str()),
                "the large member was being written"
            );
            assert_eq!(source.raw_os_error(), enospc(), "{failed:?}");
        }
        other => panic!("a full volume fails the restore with its error: {other:?}"),
    }
    assert!(filled, "the volume filled part-way through the member");
    assert!(!target.exists(), "nothing is published at the target");
    assert!(entries(&parent).is_empty(), "no staging is left: {:?}", entries(&parent));
    verify_encrypted_backup(&good.path, PASSWORD).expect("the backup still verifies");
    assert_eq!(live_state(&hub.store), before, "the live data are as they were");

    restore_encrypted_backup(&good.path, PASSWORD, &target).expect("with room, it restores");
    assert_eq!(
        fs::read(target.join("packs").join("sha256").join(&large)).unwrap().len(),
        LARGE
    );
}

/// Where nothing may be removed, a run that fills the volume gives its space
/// back through its own descriptor, and later reports name the file that stays.
#[test]
fn data_recovery_m06_t15_a_failed_partial_is_emptied_and_named_where_nothing_is_removed() {
    let hub = hub(VolumeTrust::EncryptionOnly);
    reference_large_pack(&hub.store, 1024 * 1024);
    let good = hub.backup(None).expect("the good generation");
    assert_eq!(good.rotation_error, None);
    tick();
    space_seam::fill_after(Some(good.archive_bytes / 2));
    let failed = hub.backup(None);
    let filled = space_seam::filled();
    space_seam::clear();
    assert!(matches!(failed, Err(DataRecoveryError::DestinationFull { .. })), "{failed:?}");
    assert!(filled, "the volume filled part-way through the archive");
    let partials: Vec<String> = entries(&hub.destination)
        .into_iter()
        .filter(|name| name.ends_with(".partial"))
        .collect();
    assert_eq!(partials.len(), 1, "{partials:?}");
    assert_eq!(fs::metadata(hub.destination.join(&partials[0])).unwrap().len(), 0);
    let note = request(&hub.destination, None)
        .unfinished_note(&hub.store)
        .expect("the file is listed");
    assert!(note.contains(&partials[0]), "{note}");
    verify_encrypted_backup(&good.path, PASSWORD).expect("the good generation verifies");
    tick();

    // A complete archive that was never published is not emptied.
    set_hook(|stage, _| {
        if stage == "before_publish" {
            HookAction::Fail(std::io::ErrorKind::BrokenPipe)
        } else {
            HookAction::Continue
        }
    });
    assert!(hub.backup(None).is_err());
    clear_hook();
    let complete = names_with_prefix(&hub.destination, ".teslatlas-hub-backup-")
        .into_iter()
        .find(|name| *name != partials[0])
        .expect("the complete partial stays");
    assert!(fs::metadata(hub.destination.join(&complete)).unwrap().len() > 0);
    tick();

    let next = hub.backup(None).expect("the next run succeeds");
    let note = next.rotation_error.expect("both files are reported");
    assert!(note.contains(&partials[0]) && note.contains(&complete), "{note}");
}

/// The start of every partial file's name.
const PARTIAL_NAME_PREFIX: &str = ".teslatlas-hub-backup-";

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// Where removals happen but the protected directory cannot be used (on a
/// full volume it cannot even be made), a failed run still gives its space
/// back, and the file that stays is reported.
#[test]
fn data_recovery_m06_t15_a_failed_partial_is_emptied_when_its_removal_is_not_possible() {
    let hub = hub(VolumeTrust::Posix);
    reference_large_pack(&hub.store, 1024 * 1024);
    let good = hub.backup(None).expect("the good generation");
    tick();
    let protected = hub.destination.join(".teslatlas-hub-removals");
    fs::create_dir(&protected).unwrap();
    fs::set_permissions(&protected, fs::Permissions::from_mode(0o777)).unwrap();

    space_seam::fill_after(Some(good.archive_bytes / 2));
    let failed = hub.backup(None);
    let filled = space_seam::filled();
    space_seam::clear();
    assert!(matches!(failed, Err(DataRecoveryError::DestinationFull { .. })), "{failed:?}");
    assert!(filled, "the volume filled part-way through the archive");
    let partial = only_child_with_prefix(&hub.destination, PARTIAL_NAME_PREFIX);
    assert_eq!(fs::metadata(&partial).unwrap().len(), 0, "its space is given back");
    tick();

    let next = hub.backup(None).expect("the next run succeeds");
    let note = next.rotation_error.expect("the file that stays is reported");
    assert!(note.contains(&file_name(&partial)), "{note}");
    verify_encrypted_backup(&good.path, PASSWORD).expect("the good generation verifies");
}

/// A recorded partial made with another recovery password can be neither
/// removed nor published by this run: it stays and is reported. A run with
/// its own password settles it.
#[test]
fn data_recovery_m06_t15_a_partial_under_another_password_is_reported() {
    let hub = hub(VolumeTrust::Posix);
    let earlier_password = Uuid::new_v4().to_string();
    let mut earlier = request(&hub.destination, None);
    earlier.password = &earlier_password;
    set_hook(|stage, _| {
        if stage == "before_publish" {
            HookAction::Crash
        } else {
            HookAction::Continue
        }
    });
    assert!(create_encrypted_backup(&hub.store, &earlier).is_err());
    clear_hook();
    let partial = only_child_with_prefix(&hub.destination, PARTIAL_NAME_PREFIX);
    tick();

    let next = hub.backup(None).expect("the next run succeeds");
    assert!(partial.exists(), "what this password does not open is kept");
    let note = next.rotation_error.expect("the kept partial is reported");
    assert!(note.contains(&file_name(&partial)), "{note}");
    tick();

    let settled = create_encrypted_backup(&hub.store, &earlier).expect("the earlier password");
    assert!(!partial.exists(), "the complete run has its own name now");
    assert_eq!(settled.rotation_error, None);
    assert_eq!(generations(&hub.destination).len(), 3);
}

/// An external drive can come back under another device number, or be away
/// while its folder is still there. Neither makes the Hub forget a partial on
/// it: the file is kept and reported, and goes once it is provably the run's.
#[test]
fn data_recovery_m06_t15_a_partial_on_a_volume_mounted_again_stays_on_record() {
    let hub = hub(VolumeTrust::Posix);
    let mut writes = 0_u32;
    set_hook(move |stage, _| {
        if stage == "write" {
            writes += 1;
            if writes == 6 {
                return HookAction::Crash;
            }
        }
        HookAction::Continue
    });
    assert!(hub.backup(None).is_err());
    clear_hook();
    let partial = only_child_with_prefix(&hub.destination, PARTIAL_NAME_PREFIX);
    let device = fs::metadata(&partial).unwrap().dev();
    let record_device = |device: u64| {
        let rows = hub
            .store
            .open()
            .unwrap()
            .execute("UPDATE backup_runs SET file_device = ?1", [device.to_string()])
            .unwrap();
        assert_eq!(rows, 1, "the partial is on record");
    };
    record_device(device.wrapping_add(1));
    tick();

    let next = hub.backup(None).expect("a run after the volume was mounted again");
    assert!(partial.exists(), "not provably the recorded object: kept");
    let note = next.rotation_error.expect("the kept partial is reported");
    assert!(note.contains(&file_name(&partial)), "{note}");
    tick();

    // The volume is away: its folder shows no such file.
    let away = hub.temporary.path().join("away");
    fs::rename(&partial, &away).unwrap();
    let without = hub.backup(None).expect("a run while the volume is away");
    assert_eq!(without.rotation_error, None);
    fs::rename(&away, &partial).unwrap();
    record_device(device);
    tick();

    let last = hub.backup(None).expect("a run with the volume as recorded");
    assert!(!partial.exists(), "the run's own partial goes");
    assert_eq!(last.rotation_error, None);
}

/// Collects the path of every older archive that a rotation reads in full.
fn observe_full_reads() -> std::rc::Rc<std::cell::RefCell<BTreeSet<PathBuf>>> {
    let reads = std::rc::Rc::new(std::cell::RefCell::new(BTreeSet::new()));
    let observed = reads.clone();
    set_hook(move |stage, path| {
        if stage == "rotation_member" {
            observed.borrow_mut().insert(path.to_path_buf());
        }
        HookAction::Continue
    });
    reads
}

/// Where a rotation reads the archive it is about to remove.
fn claimed(path: &Path) -> PathBuf {
    path.with_file_name(".teslatlas-hub-removals").join(file_name(path))
}

/// Within the keep count no older archive is read, and beyond it only the one
/// that is about to go.
#[test]
fn data_recovery_m06_t15_rotation_reads_only_the_archive_that_goes() {
    let hub = hub(VolumeTrust::Posix);
    let reads = observe_full_reads();
    let mut paths = Vec::new();
    for _ in 0..3 {
        let report = hub.backup(Some(3)).expect("within the keep count");
        assert_eq!((report.rotated_generations, report.rotation_error), (0, None));
        paths.push(report.path);
        tick();
    }
    assert!(reads.borrow().is_empty(), "no kept archive was read");
    let report = hub.backup(Some(3)).expect("one beyond the keep count");
    clear_hook();
    assert_eq!((report.rotated_generations, report.rotation_error), (1, None));
    assert!(!paths[0].exists(), "the oldest goes");
    assert_eq!(
        reads.borrow().iter().collect::<Vec<_>>(),
        [&claimed(&paths[0])],
        "kept archives that have not changed are not read again"
    );
}

/// A kept archive is read again when its file has changed, or when its last
/// full read is more than 30 days old.
#[test]
fn data_recovery_m06_t15_rotation_reads_a_changed_or_long_unread_archive_again() {
    let hub = hub(VolumeTrust::Posix);
    let first = hub.backup(Some(2)).expect("first");
    tick();
    let second = hub.backup(Some(2)).expect("second");
    let record = hub
        .store
        .database_path()
        .with_file_name("backup-archive-reads.json");
    let mut value: Value = serde_json::from_slice(&fs::read(&record).expect("record")).unwrap();
    for read in value["reads"].as_array_mut().expect("reads") {
        let read_at_ms = read["read_at_ms"].as_i64().expect("time");
        read["read_at_ms"] = Value::from(read_at_ms - 31 * 24 * 60 * 60 * 1000);
    }
    fs::write(&record, serde_json::to_vec(&value).unwrap()).unwrap();
    tick();

    let reads = observe_full_reads();
    let third = hub.backup(Some(2)).expect("third");
    clear_hook();
    assert_eq!(third.rotated_generations, 1, "{:?}", third.rotation_error);
    assert!(reads.borrow().contains(&second.path), "a long unread archive is read again");
    assert!(!first.path.exists());
    // Long enough for the coarsest file times to differ.
    std::thread::sleep(std::time::Duration::from_millis(50));

    let mut bytes = fs::read(&third.path).unwrap();
    let near_end = bytes.len() - 5;
    bytes[near_end] ^= 0x01;
    fs::write(&third.path, &bytes).unwrap();
    let fourth = hub.backup(Some(2)).expect("fourth");
    assert_eq!(fourth.rotated_generations, 0, "the damaged one does not count");
    let note = fourth.rotation_error.expect("the damaged archive is reported");
    assert!(note.contains(&file_name(&third.path)), "{note}");
    verify_encrypted_backup(&second.path, PASSWORD).expect("the good older one stays");
}

/// A generation this Hub made while its clock was ahead, complete and
/// authentic, dated `created_at_ms`.
fn generation_dated(hub: &Hub, created_at_ms: i64) -> PathBuf {
    let catalogue: &[u8] = b"synthetic catalogue";
    let manifest = BackupManifest {
        kind: STREAMED_BACKUP_KIND.to_owned(),
        generation: Uuid::new_v4(),
        created_at_ms,
        build: BUILD_VERSION.to_owned(),
        hub_schema: SCHEMA_VERSION,
        protocol: expected_protocol(),
        installation_id: hub.store.installation_id().expect("installation"),
        scope: BACKUP_SCOPE.to_owned(),
        excluded_host_state: excluded_host_state_strings(),
        members: Vec::new(),
        member_count: Some(1),
        payload_bytes: Some(catalogue.len() as u64),
    };
    write_test_archive(
        &hub.destination,
        PASSWORD,
        TEST_KDF,
        &canonical_json(&manifest).expect("manifest"),
        &[(CATALOGUE_MEMBER, catalogue)],
        true,
    )
    .expect("dated generation")
}

/// The clock ran ahead and was then corrected: the archive dated in the
/// future stays and is reported, and takes no place from a real recent one.
#[test]
fn data_recovery_m06_t15_a_generation_dated_ahead_does_not_push_out_a_recent_one() {
    const YEAR_MS: i64 = 365 * 24 * 60 * 60 * 1000;
    let hub = hub(VolumeTrust::Posix);
    let ahead = generation_dated(&hub, current_epoch_ms().expect("clock") + YEAR_MS);
    let oldest = hub.backup(None).expect("oldest");
    tick();
    let previous = hub.backup(None).expect("previous");
    tick();
    let latest = hub.backup(Some(2)).expect("rotating backup");
    assert_eq!(latest.rotated_generations, 1);
    assert!(!oldest.path.exists(), "the oldest real generation goes");
    verify_encrypted_backup(&previous.path, PASSWORD).expect("the recent one is kept");
    assert!(ahead.exists(), "the one dated ahead is kept");
    let note = latest.rotation_error.expect("it is reported");
    let name = ahead.file_name().unwrap().to_string_lossy().into_owned();
    assert!(note.contains(&name), "{note}");
}

/// Finding 2, plaintext streamed directory: the volume fills part-way through
/// a backup's envelope (after its payload is staged, the manifest written,
/// the completion marker cut short) and part-way through a restore's pack
/// copies. Each run fails with an error; the previous good backup is the
/// only entry left and still verifies, the live data are as they were,
/// nothing is published and no staging is left. With room again, the good
/// backup restores.
#[test]
fn data_recovery_m06_t15_a_volume_filling_partway_fails_plaintext_streamed_runs_safely() {
    let (temporary, store) = create_fixture();
    let (manifest, _) = publish_schema_22_fixture(&store);
    reference_synthetic_packs(&store, manifest.snapshot_id, 4_200);
    let backups = temporary.path().join("backups");
    fs::create_dir(&backups).unwrap();
    fs::set_permissions(&backups, fs::Permissions::from_mode(0o700)).unwrap();
    let good_path = backups.join("good");
    let good = create_data_backup(&store, &good_path).expect("the good backup");
    let good_manifest = good_path.join("backup-v5.json");
    assert!(good_manifest.exists(), "the streamed directory format");
    let before = live_state(&store);

    // Backup: room for the manifest and a few bytes of the marker.
    let manifest_bytes = fs::metadata(&good_manifest).unwrap().len();
    space_seam::fill_after(Some(manifest_bytes + 10));
    let failed = create_data_backup(&store, &backups.join("failed"));
    let filled = space_seam::filled();
    space_seam::clear();
    assert!(
        matches!(&failed, Err(DataRecoveryError::Io { source, .. }) if source.raw_os_error() == enospc()),
        "a full destination fails the backup: {failed:?}"
    );
    assert!(filled, "the volume filled part-way through the envelope");
    assert_eq!(entries(&backups), vec!["good".to_owned()], "only the good backup is left");
    verify_data_backup(&good_path).expect("the good backup verifies");
    assert_eq!(live_state(&store), before, "the live data are as they were");

    // Restore: room for the catalogue and half of the packs' bytes.
    let catalogue = fs::metadata(good_path.join("data").join("hub.sqlite")).unwrap().len();
    let target = temporary.path().join("restored");
    space_seam::fill_after(Some(catalogue + (good.total_bytes - catalogue) / 2));
    let failed = restore_data_backup(&good_path, &target);
    let filled = space_seam::filled();
    space_seam::clear();
    match &failed {
        Err(DataRecoveryError::Io { path, source, .. }) => {
            assert!(
                path.parent().is_some_and(|parent| parent.ends_with("packs/sha256")),
                "a pack was being copied: {}",
                path.display()
            );
            assert_eq!(source.raw_os_error(), enospc(), "{failed:?}");
        }
        other => panic!("a full volume fails the restore with its error: {other:?}"),
    }
    assert!(filled, "the volume filled part-way through the packs");
    assert!(!target.exists(), "nothing is published at the target");
    assert!(
        names_with_prefix(temporary.path(), ENCRYPTED_STAGING_PREFIX).is_empty(),
        "no staging is left"
    );
    verify_data_backup(&good_path).expect("the backup still verifies");
    assert_eq!(live_state(&store), before, "the live data are as they were");

    let restored = restore_data_backup(&good_path, &target).expect("with room, it restores");
    assert_eq!(restored.member_count, good.member_count);
}
