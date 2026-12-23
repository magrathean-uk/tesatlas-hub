// SPDX-License-Identifier: AGPL-3.0-only

// Encrypted archives written once and committed, opened by today's code. A
// change to the writer and the reader together, or a changed default in the
// cipher library, keeps every round-trip test green while it closes every
// archive an owner already has. These two are what such a change breaks.
//
// Never write them again: an archive that no longer opens is the finding. When
// the format or the data schema changes, add one more. Synthetic data only.

use std::io::Write as _;

use super::*;
use crate::data_recovery::{
    EncryptedBackupRequest,
    archive_crypto::KdfParams,
    backup_admission::{VolumeTrust, test_seam},
    create_encrypted_backup,
    encrypted_backup::{
        archive_manifest, canonical_archive_name, clear_hook, write_test_archive_in_chunks,
    },
    restore_encrypted_backup, verify_encrypted_backup,
};

/// The password of the committed archives only.
const PASSWORD: &str = "synthetic archive fixture password";
/// The least memory cost and chunk size that a shipped build reads.
const FIXTURE_KDF: KdfParams = KdfParams {
    memory_kib: 19 * 1024,
    passes: 1,
    lanes: 1,
};
const FIXTURE_CHUNK_BYTES: usize = 64 * 1024;
/// The layout before the streamed one: the manifest lists every member. Its
/// catalogue has data schema 78.
const LISTED_V4: &str = "listed-v4-schema-78.tlbk";
/// The streamed layout, as the backup operation wrote it at data schema 85.
const STREAMED_V5: &str = "streamed-v5-schema-85.tlbk";
const ACCOUNT_KEY: &str = "archive-fixture-account";
const VEHICLE_KEY: &str = "archive-fixture-vehicle";
const PACKS: [&[u8]; 2] = [b"archive fixture pack one", b"archive fixture pack two"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/backup-archives")
}

/// Verify and restore the committed archive `name`, and compare what comes
/// back with the constants above.
fn assert_still_opens(name: &str, kind: &str, schema: i32) {
    clear_hook();
    test_seam::force(Some(VolumeTrust::Posix));
    let committed = fixtures().join(name);
    let bytes = fs::read(&committed)
        .unwrap_or_else(|error| panic!("the committed archive {}: {error}", committed.display()));
    let temporary = crate::private_tempdir().expect("private folder");
    let copy = temporary.path().join("copy");
    fs::write(&copy, &bytes).expect("copy");
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o600)).expect("private copy");

    let manifest = archive_manifest(&copy, PASSWORD).expect("the manifest authenticates");
    assert_eq!((manifest.kind.as_str(), manifest.hub_schema), (kind, schema));
    let archive = temporary
        .path()
        .join(canonical_archive_name(&manifest).expect("archive name"));
    fs::rename(&copy, &archive).expect("the name its manifest implies");

    let verified = verify_encrypted_backup(&archive, PASSWORD).expect("verifies");
    let restored = temporary.path().join("restored");
    let report = restore_encrypted_backup(&archive, PASSWORD, &restored).expect("restores");
    assert_eq!(report.generation, verified.generation);
    assert_eq!(report.member_count, verified.member_count);
    assert_eq!(report.installation_id, manifest.installation_id);

    for pack in PACKS {
        let path = restored
            .join("packs/sha256")
            .join(format!("{}.sqlite.zst", sha256_bytes_hex(pack)));
        assert_eq!(fs::read(path).expect("restored pack"), pack);
    }
    let catalogue = open_immutable_catalogue(&restored).expect("restored catalogue");
    let (rows, restored_schema): (i64, i32) = catalogue
        .query_row(
            "SELECT (SELECT COUNT(*) FROM vehicles
                       JOIN source_identities USING (source_id)
                      WHERE source_key = ?1 AND source_vehicle_key = ?2),
                    (SELECT user_version FROM pragma_user_version())",
            [ACCOUNT_KEY, VEHICLE_KEY],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("restored rows");
    assert_eq!(rows, 1, "the archived vehicle is back");
    assert_eq!(restored_schema, SCHEMA_VERSION, "migrated to this build's schema");
}

#[test]
fn a_committed_listed_archive_of_schema_78_still_restores() {
    assert_still_opens(LISTED_V4, BACKUP_KIND, 78);
}

#[test]
fn a_committed_streamed_archive_still_restores() {
    assert_still_opens(STREAMED_V5, STREAMED_BACKUP_KIND, 85);
}

/// Commit `archive` as `name`, unless one is there already.
fn commit(name: &str, archive: &Path) {
    let bytes = fs::read(archive).expect("new archive");
    fs::create_dir_all(fixtures()).expect("fixture folder");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(fixtures().join(name))
        .expect("a new fixture");
    file.write_all(&bytes).expect("fixture bytes");
}

/// Writes the committed archives that are missing:
/// `cargo test --locked --lib write_the_missing_committed_archives -- --ignored`
#[test]
#[ignore = "writes test fixtures into the source tree"]
fn write_the_missing_committed_archives() {
    clear_hook();
    test_seam::force(Some(VolumeTrust::Posix));
    if !fixtures().join(LISTED_V4).exists() {
        let folder = crate::private_tempdir().expect("private folder");
        commit(LISTED_V4, &listed_schema_78_archive(folder.path()));
    }
    if !fixtures().join(STREAMED_V5).exists() {
        assert_eq!(SCHEMA_VERSION, 85, "this archive is of an earlier schema; add a new one");
        let (temporary, store) = create_fixture();
        publish_schema_22_fixture(&store);
        reference_packs(&store, PACKS.map(<[u8]>::to_vec));
        let source = store
            .register_source(&SourceDescriptor::new("tesla_owner_api", ACCOUNT_KEY), 1_000)
            .expect("account");
        store
            .register_vehicle(&VehicleDescriptor::new(source.source_id, VEHICLE_KEY), 1_001)
            .expect("vehicle");
        let destination = temporary.path().join("destination");
        private_backup_destination(&destination);
        let mut request = EncryptedBackupRequest::new(&destination, PASSWORD);
        request.kdf = FIXTURE_KDF;
        request.chunk_bytes = FIXTURE_CHUNK_BYTES;
        let report = create_encrypted_backup(&store, &request).expect("backup");
        commit(STREAMED_V5, &report.path);
    }
}

/// An archive as builds of schema 78 wrote them. No code writes that layout
/// any more, so the test writer builds it from the stored directory backup of
/// that schema, with one vehicle and two packs added.
fn listed_schema_78_archive(folder: &Path) -> PathBuf {
    let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-backup");
    let catalogue = folder.join("catalogue.sqlite");
    fs::write(&catalogue, fs::read(stored.join(CATALOGUE_MEMBER)).expect("stored catalogue"))
        .expect("catalogue copy");
    let connection = Connection::open(&catalogue).expect("catalogue");
    let source_id = Uuid::from_u128(0x78_01).to_string();
    connection
        .execute(
            "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
             VALUES (?1, 'tesla_owner_api', 1, 1000)",
            [&source_id],
        )
        .expect("source");
    connection
        .execute(
            "INSERT INTO source_identities(source_id, source_kind, source_key)
             VALUES (?1, 'tesla_owner_api', ?2)",
            [source_id.as_str(), ACCOUNT_KEY],
        )
        .expect("source identity");
    connection
        .execute(
            "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms,
                 last_seen_at_ms)
             VALUES (?1, ?2, ?3, 1001, 1001)",
            [
                Uuid::from_u128(0x78_02).to_string().as_str(),
                source_id.as_str(),
                VEHICLE_KEY,
            ],
        )
        .expect("vehicle");
    drop(connection);

    let mut bodies = vec![(
        CATALOGUE_MEMBER.to_owned(),
        fs::read(&catalogue).expect("catalogue bytes"),
    )];
    for pack in PACKS {
        bodies.push((
            format!("{PACK_DIRECTORY}/{}.sqlite.zst", sha256_bytes_hex(pack)),
            pack.to_vec(),
        ));
    }
    bodies.sort();
    let mut manifest: BackupManifest =
        parse_canonical_json(&fs::read(stored.join(MANIFEST_NAME)).expect("stored manifest"))
            .expect("schema 78 manifest");
    manifest.members = bodies
        .iter()
        .map(|(path, bytes)| BackupMember {
            path: path.clone(),
            size: bytes.len() as u64,
            mode: PRIVATE_FILE_MODE,
            sha256: sha256_bytes_hex(bytes),
        })
        .collect();
    validate_manifest(&manifest).expect("a listed manifest");
    let records: Vec<(&str, &[u8])> = bodies
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    write_test_archive_in_chunks(
        folder,
        PASSWORD,
        FIXTURE_KDF,
        FIXTURE_CHUNK_BYTES,
        &canonical_json(&manifest).expect("manifest bytes"),
        &records,
        false,
    )
    .expect("listed archive")
}
