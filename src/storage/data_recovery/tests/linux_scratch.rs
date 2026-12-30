// SPDX-License-Identifier: AGPL-3.0-only

// H8 (Linux only): encrypted backups of catalogues above the in-memory cap. The
// working copy is plaintext only in a private folder on the data directory's
// filesystem, unlinked as soon as the run no longer needs it by name, and a
// killed run's folder is removed at the next start. Synthetic data only, in
// temporary stores; no network and no collector run.

use std::{
    cell::RefCell,
    io::Read,
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};

use rusqlite::params;
use sha2::{Digest, Sha256};

use super::large_catalogues::working_folder_problem;
use super::*;
use crate::data_recovery::{
    EncryptedBackupRequest,
    archive_crypto::KdfParams,
    backup_admission::{VolumeTrust, test_seam},
    create_encrypted_backup, encrypted_backup_space_needs,
    encrypted_backup::{
        DATA_SCRATCH_DIRECTORY, HookAction, clear_hook, default_scratch_for,
        force_default_scratch, force_scratch_above, set_hook,
    },
    encrypted_scratch::{EncryptedScratch, test_support},
    restore_encrypted_backup, sweep_backup_scratch, verify_encrypted_backup,
};

const PASSWORD: &str = "correct horse battery staple";
const TEST_KDF: KdfParams = KdfParams {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};
const SCRATCH_PREFIX: &str = "teslatlas-hub-backup-scratch-"; // rename:keep
const CHILD_ENV: &str = "TESATLAS_HUB_H8_KILLED_RUN_READY";
/// Tables whose rows a backup removes or a restore replaces on purpose:
/// credentials, pairing and collector authority, backup pins and runs, and
/// the restore's fresh cursor and device state.
const RESET_TABLE_WORDS: &[&str] = &[
    "credential", "pairing", "paired", "device", "cursor", "authority", "backup_", "bearer",
    "collector",
];

struct Hub {
    temporary: tempfile::TempDir,
    store: HubStore,
    destination: PathBuf,
}

fn private_folder(path: &Path) {
    fs::create_dir_all(path).expect("folder");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("private");
}

fn hub() -> Hub {
    clear_hook();
    test_seam::force(None);
    let (temporary, store) = create_fixture();
    publish_schema_22_fixture(&store);
    let destination = temporary.path().join("destination");
    private_folder(&destination);
    Hub {
        temporary,
        store,
        destination,
    }
}

impl Hub {
    fn data(&self) -> PathBuf {
        self.store.database_path().parent().unwrap().to_path_buf()
    }

    fn request(&self) -> EncryptedBackupRequest<'_> {
        let mut request = EncryptedBackupRequest::new(&self.destination, PASSWORD);
        request.kdf = TEST_KDF;
        request.chunk_bytes = 4096;
        request
    }

    /// History-like rows with their own IDs and a canary in some of them,
    /// checkpointed into the catalogue file.
    fn add_rows(&self, canary: &str, rows: i64) {
        let connection = self.store.open().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS h8_history(id INTEGER PRIMARY KEY, kind TEXT NOT NULL,
                   body BLOB NOT NULL);",
            )
            .unwrap();
        connection
            .execute(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
                 INSERT INTO h8_history(id, kind, body)
                 SELECT 1000 + i * 7, CASE WHEN i % 3 = 0 THEN 'charge' ELSE 'drive' END,
                        CASE WHEN i % 64 = 0 THEN CAST(?2 AS BLOB) || randomblob(512)
                             ELSE randomblob(512) END
                   FROM n",
                params![rows, canary],
            )
            .unwrap();
        connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
    }

    fn pin_rows(&self) -> i64 {
        self.store
            .open()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM backup_pack_pins", [], |row| row.get(0))
            .unwrap()
    }
}

/// What a restore must keep: the schema, every table's row count except the
/// tables a backup resets on purpose, and the IDs of the history rows.
#[derive(Debug, PartialEq, Eq)]
struct CatalogueFacts {
    schema_sha256: String,
    user_version: i64,
    counts: BTreeMap<String, i64>,
    drive_ids: String,
    charge_ids: String,
}

fn catalogue_facts(path: &Path) -> CatalogueFacts {
    let connection =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).expect("catalogue");
    let mut schema = Sha256::new();
    let mut tables = Vec::new();
    {
        let mut statement = connection
            .prepare(
                "SELECT type, name, tbl_name, COALESCE(sql, '') FROM sqlite_schema
                 WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name",
            )
            .unwrap();
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .unwrap();
        for row in rows {
            let (kind, name, table, sql) = row.unwrap();
            schema.update(format!("{kind}\0{name}\0{table}\0{sql}\n"));
            if kind == "table" {
                tables.push(name);
            }
        }
    }
    let counts = tables
        .iter()
        .filter(|name| !RESET_TABLE_WORDS.iter().any(|word| name.contains(word)))
        .map(|name| {
            let count: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM \"{name}\""), [], |row| row.get(0))
                .unwrap();
            (name.clone(), count)
        })
        .collect();
    let ids = |kind: &str| -> String {
        let mut digest = Sha256::new();
        let mut statement = connection
            .prepare("SELECT id FROM h8_history WHERE kind = ?1 ORDER BY id")
            .unwrap();
        for id in statement.query_map([kind], |row| row.get::<_, i64>(0)).unwrap() {
            digest.update(id.unwrap().to_be_bytes());
        }
        hex::encode(digest.finalize())
    };
    CatalogueFacts {
        schema_sha256: hex::encode(schema.finalize()),
        user_version: connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap(),
        counts,
        drive_ids: ids("drive"),
        charge_ids: ids("charge"),
    }
}

/// Regular files under `root` holding `needle`, read in bounded pieces.
fn files_holding(root: &Path, needle: &[u8]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file() && holds(&path, needle) {
                found.push(path);
            }
        }
    }
    found
}

fn holds(path: &Path, needle: &[u8]) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut window = vec![0_u8; needle.len() - 1 + 1024 * 1024];
    let mut carried = 0;
    loop {
        let read = match file.read(&mut window[carried..]) {
            Ok(0) | Err(_) => return false,
            Ok(read) => read,
        };
        let filled = carried + read;
        if crate::test_bytes::contains(&window[..filled], needle) {
            return true;
        }
        carried = (needle.len() - 1).min(filled);
        window.copy_within(filled - carried..filled, 0);
    }
}

fn is_live_catalogue(data: &Path, path: &Path) -> bool {
    path.parent() == Some(data)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("hub.sqlite"))
}

fn run_folders(location: &Path) -> Vec<PathBuf> {
    fs::read_dir(location)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with(SCRATCH_PREFIX))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The packaged service has no `TMPDIR`: its default scratch is the Hub's own
/// folder in the data directory. A set, absolute `TMPDIR` is honoured.
#[test]
fn h8_default_scratch_is_tmpdir_or_the_hubs_own_folder() {
    let data = Path::new("/var/lib/tesatlas-hub");
    assert_eq!(default_scratch_for(None, data), data.join(DATA_SCRATCH_DIRECTORY));
    assert_eq!(
        default_scratch_for(Some("/srv/scratch".into()), data),
        PathBuf::from("/srv/scratch")
    );
    assert_eq!(
        default_scratch_for(Some("relative".into()), data),
        data.join(DATA_SCRATCH_DIRECTORY)
    );
    assert_eq!(default_scratch_for(Some("".into()), data), data.join(DATA_SCRATCH_DIRECTORY));
}

/// A catalogue above the threshold, with no temporary folder named, backs up
/// through the Hub's own folder in the data directory (made 0700), verifies
/// and restores with equal schema, counts and IDs. The plaintext copy exists
/// only in the run's private working folder while the copy is held; from the
/// seal on, and after the run, no file on disk holds the canary but the live
/// catalogue. A wrong password is refused and writes nothing.
#[test]
fn h8_backup_above_the_threshold_uses_the_hubs_own_scratch_and_restores_equal() {
    let hub = hub();
    let canary = format!("h8-scratch-canary-{}", Uuid::new_v4());
    // Enough rows for several canaries and many archive chunks; the threshold
    // is forced, so the size does not choose the path.
    hub.add_rows(&canary, 300);
    let data = hub.data();
    let own = data.join(DATA_SCRATCH_DIRECTORY);
    assert!(!own.exists(), "precondition: the Hub's scratch folder is made on first need");
    let data_device = fs::metadata(&data).unwrap().dev();

    force_scratch_above(Some(0));
    force_default_scratch(Some(own.clone()));
    // Measuring writes nothing.
    let needs = encrypted_backup_space_needs(&hub.store, &hub.request()).expect("needs");
    assert!(needs.scratch_bytes > 0);
    assert_eq!(needs.scratch_directory, own);
    assert!(!own.exists(), "measuring made no folder");

    let root = hub.temporary.path().to_path_buf();
    let run_root = Rc::new(RefCell::new(None::<PathBuf>));
    let problems = Rc::new(RefCell::new(Vec::<String>::new()));
    let stages = Rc::new(RefCell::new(Vec::<String>::new()));
    let (seen_root, found, seen) = (run_root.clone(), problems.clone(), stages.clone());
    let (scan_data, needle, scan_root) = (data.clone(), canary.clone(), root.clone());
    set_hook(move |stage, path| {
        if stage == "scratch_copied" {
            let folder = path.parent().unwrap().to_path_buf();
            if folder.parent() != Some(scan_data.join(DATA_SCRATCH_DIRECTORY).as_path()) {
                found.borrow_mut().push(format!("working folder {} is not in the Hub's own folder", folder.display()));
            }
            if let Some(problem) = working_folder_problem(&folder, data_device) {
                found.borrow_mut().push(problem);
            }
            *seen_root.borrow_mut() = Some(folder);
        }
        if matches!(
            stage,
            "scratch_copied" | "catalogue_copied" | "catalogue_sealed" | "record" | "write"
                | "before_publish"
        ) {
            seen.borrow_mut().push(stage.to_owned());
            let holding_copy = matches!(stage, "scratch_copied" | "catalogue_copied");
            let folder = seen_root.borrow().clone();
            for path in files_holding(&scan_root, needle.as_bytes()) {
                let in_working_folder = folder.as_ref().is_some_and(|folder| path.starts_with(folder));
                if is_live_catalogue(&scan_data, &path) || (holding_copy && in_working_folder) {
                    continue;
                }
                found.borrow_mut().push(format!("canary in {} at {stage}", path.display()));
            }
            if holding_copy && !folder.as_ref().is_some_and(|folder| holds(&folder.join("catalogue.sqlite"), needle.as_bytes())) {
                found.borrow_mut().push(format!("the copy is not in the working folder at {stage}"));
            }
        }
        HookAction::Continue
    });
    let report = create_encrypted_backup(&hub.store, &hub.request()).expect("backup");
    clear_hook();
    assert!(problems.borrow().is_empty(), "{:?}", problems.borrow());
    assert!(stages.borrow().iter().any(|stage| stage == "write"), "{:?}", stages.borrow());
    let folder = run_root.borrow().clone().expect("the run used the scratch path");
    assert!(!folder.exists(), "the working folder is removed");
    let own_metadata = fs::metadata(&own).unwrap();
    assert_eq!(own_metadata.mode() & 0o7777, 0o700, "the Hub's scratch folder is private");
    assert_eq!(fs::read_dir(&own).unwrap().count(), 0, "nothing is left in it");
    assert_eq!(hub.pin_rows(), 0);
    let leftovers: Vec<_> = files_holding(&root, canary.as_bytes())
        .into_iter()
        .filter(|path| !is_live_catalogue(&data, path))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    verify_encrypted_backup(&report.path, PASSWORD).expect("verify");
    assert!(verify_encrypted_backup(&report.path, "not the recovery password").is_err());
    test_seam::force(Some(VolumeTrust::Posix));
    let refused = root.join("refused");
    assert!(restore_encrypted_backup(&report.path, "not the recovery password", &refused).is_err());
    assert!(!refused.exists(), "a wrong password writes nothing");
    let restored = root.join("restored");
    restore_encrypted_backup(&report.path, PASSWORD, &restored).expect("restore");
    test_seam::force(None);
    let live = catalogue_facts(hub.store.database_path());
    let back = catalogue_facts(&restored.join("hub.sqlite"));
    assert_eq!(live.counts.get("h8_history"), Some(&300));
    assert_eq!(back, live, "schema, counts and IDs survive");
    assert!(holds(&restored.join("hub.sqlite"), canary.as_bytes()));
}

/// On Linux the working copy is not encrypted, so a scratch folder on another
/// filesystem than the data directory is refused before anything is copied.
#[test]
fn h8_scratch_on_another_filesystem_is_refused_before_copying() {
    let hub = hub();
    let Ok(other) = tempfile::Builder::new().prefix("h8-other-").tempdir_in("/dev/shm") else {
        assert!(
            std::env::var_os("TESATLAS_HUB_ALLOW_SKIPPED_TESTS").is_some(),
            "/dev/shm is not writable; set TESATLAS_HUB_ALLOW_SKIPPED_TESTS to go without this check"
        );
        return;
    };
    if fs::metadata(other.path()).unwrap().dev() == fs::metadata(hub.data()).unwrap().dev() {
        assert!(
            std::env::var_os("TESATLAS_HUB_ALLOW_SKIPPED_TESTS").is_some(),
            "/dev/shm is on the data directory's filesystem; set TMPDIR to another one, or set TESATLAS_HUB_ALLOW_SKIPPED_TESTS to go without this check"
        );
        return;
    }
    fs::set_permissions(other.path(), fs::Permissions::from_mode(0o700)).unwrap();
    force_scratch_above(Some(0));
    let stages = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = stages.clone();
    set_hook(move |stage, _| {
        seen.borrow_mut().push(stage.to_owned());
        HookAction::Continue
    });
    let mut request = hub.request();
    request.scratch_directory = Some(other.path());
    let error = create_encrypted_backup(&hub.store, &request).expect_err("refused");
    let measured = encrypted_backup_space_needs(&hub.store, &request).expect_err("refused");
    clear_hook();
    assert!(error.to_string().contains("same filesystem"), "{error}");
    assert!(measured.to_string().contains("same filesystem"), "{measured}");
    assert_eq!(stages.borrow().as_slice(), ["space_measured"], "nothing attached or copied");
    assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    assert_eq!(hub.pin_rows(), 0);
}

/// The sweep removes a killed run's working folder (its lock gone with the
/// process) and leaves a live run's folder alone.
#[test]
fn h8_sweep_removes_only_unlocked_working_folders() {
    let hub = hub();
    let location = hub.temporary.path().join("scratch");
    private_folder(&location);
    force_default_scratch(Some(location.clone()));
    let live = EncryptedScratch::create_at(location.clone(), 0).expect("live scratch");
    let killed = EncryptedScratch::create_at(location.clone(), 0).expect("killed scratch");
    for scratch in [&live, &killed] {
        scratch.create_private_file("catalogue.sqlite").unwrap();
        fs::write(scratch.path("catalogue.sqlite"), b"h8 plaintext").unwrap();
        fs::write(scratch.path("catalogue.sqlite-wal"), b"h8 plaintext").unwrap();
    }
    let (live_root, killed_root) = (live.root().to_path_buf(), test_support::abandon(killed));
    assert!(killed_root.join("catalogue.sqlite").exists(), "a killed run leaves its copy");
    sweep_backup_scratch(&hub.data(), None);
    clear_hook();
    assert!(!killed_root.exists(), "the killed run's folder is removed");
    assert!(live_root.join("catalogue.sqlite").exists(), "a live run's folder stays");
    drop(live);
    assert!(!live_root.exists());
    assert!(location.exists(), "the scratch location itself stays");
}

/// A backup process killed (SIGKILL) while it holds its working copy leaves
/// the copy in its private folder; the start-time sweep removes it and the
/// next backup runs.
#[test]
fn h8_killed_backup_leaves_its_copy_for_the_start_sweep() {
    let work = tempfile::tempdir().expect("work folder");
    let ready = work.path().join("ready");
    let module = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, rest)| rest);
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            &format!("{module}::h8_killed_backup_child"),
            "--ignored",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, &ready)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("child run");
    let deadline = Instant::now() + Duration::from_secs(180);
    while !ready.join("done").exists() {
        assert!(Instant::now() < deadline, "the child never reached its copy");
        assert!(child.try_wait().unwrap().is_none(), "the child ended before its copy");
        std::thread::sleep(Duration::from_millis(50));
    }
    child.kill().expect("SIGKILL");
    child.wait().unwrap();
    let field = |name: &str| PathBuf::from(fs::read_to_string(ready.join(name)).unwrap());
    let (temporary, data, folder) = (field("temporary"), field("data"), field("folder"));
    let canary = fs::read_to_string(ready.join("canary")).unwrap();
    let own = data.join(DATA_SCRATCH_DIRECTORY);
    assert!(
        holds(&folder.join("catalogue.sqlite"), canary.as_bytes()),
        "the killed run left its plaintext copy in its working folder"
    );
    assert_eq!(working_folder_problem(&folder, fs::metadata(&data).unwrap().dev()), None);

    // The service's start.
    force_default_scratch(Some(own.clone()));
    sweep_backup_scratch(&data, None);
    clear_hook();
    assert!(!folder.exists(), "the start sweep removed the killed run's folder");
    assert!(run_folders(&own).is_empty());
    let leftovers: Vec<_> = files_holding(&temporary, canary.as_bytes())
        .into_iter()
        .filter(|path| !is_live_catalogue(&data, path))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    // The next backup works.
    let store = HubStore::initialize(&data).expect("reopen the killed run's store");
    let destination = temporary.join("destination-after");
    private_folder(&destination);
    let mut request = EncryptedBackupRequest::new(&destination, PASSWORD);
    request.kdf = TEST_KDF;
    request.chunk_bytes = 4096;
    force_scratch_above(Some(0));
    force_default_scratch(Some(own.clone()));
    let report = create_encrypted_backup(&store, &request).expect("the next backup");
    clear_hook();
    verify_encrypted_backup(&report.path, PASSWORD).expect("verify");
    assert!(run_folders(&own).is_empty());
    drop(store);
    fs::remove_dir_all(&temporary).expect("remove the killed run's fixture");
}

/// The killed run, started by the test above in its own process: it stops
/// while it holds the working copy and waits to be killed.
#[test]
#[ignore = "run in its own process by h8_killed_backup_leaves_its_copy_for_the_start_sweep"]
fn h8_killed_backup_child() {
    let Some(ready) = std::env::var_os(CHILD_ENV).map(PathBuf::from) else {
        return;
    };
    let hub = hub();
    let canary = format!("h8-killed-canary-{}", Uuid::new_v4());
    hub.add_rows(&canary, 2_000);
    let data = hub.data();
    let temporary = hub.temporary.keep();
    fs::create_dir_all(&ready).unwrap();
    fs::write(ready.join("temporary"), temporary.as_os_str().as_encoded_bytes()).unwrap();
    fs::write(ready.join("data"), data.as_os_str().as_encoded_bytes()).unwrap();
    fs::write(ready.join("canary"), &canary).unwrap();
    force_scratch_above(Some(0));
    force_default_scratch(Some(data.join(DATA_SCRATCH_DIRECTORY)));
    let marker = ready.clone();
    set_hook(move |stage, path| {
        if stage == "scratch_copied" {
            let folder = path.parent().unwrap();
            fs::write(marker.join("folder"), folder.as_os_str().as_encoded_bytes()).unwrap();
            fs::write(marker.join("done"), b"").unwrap();
            loop {
                std::thread::sleep(Duration::from_secs(60));
            }
        }
        HookAction::Continue
    });
    let destination = hub.destination.clone();
    let mut request = EncryptedBackupRequest::new(&destination, PASSWORD);
    request.kdf = TEST_KDF;
    let _ = create_encrypted_backup(&hub.store, &request);
}
