// SPDX-License-Identifier: AGPL-3.0-only

// A backup or restore that is told to stop ends at its next step and leaves
// nothing readable behind: no working copy, no staging, no pins, no partial.
// Synthetic data only, in temporary stores.

#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::{cell::RefCell, rc::Rc};
use std::{
    io::Write as _,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use super::*;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::data_recovery::encrypted_backup::force_scratch_above;
use crate::data_recovery::{
    EncryptedBackupReport, EncryptedBackupRequest,
    archive_crypto::KdfParams,
    backup_admission::{VolumeTrust, test_seam},
    create_encrypted_backup,
    encrypted_backup::{HookAction, clear_hook, restore_until_cancelled, set_hook},
    read_recovery_password, restore_encrypted_backup,
    stopped_run::StoppableRun,
};

const PASSWORD: &str = "correct horse battery staple";
const TEST_KDF: KdfParams = KdfParams {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};
const CHILD_ENV: &str = "TESATLAS_HUB_STOPPED_RESTORE_CHILD";

struct Hub {
    temporary: tempfile::TempDir,
    store: HubStore,
    destination: PathBuf,
}

fn hub() -> Hub {
    clear_hook();
    test_seam::force(Some(VolumeTrust::Posix));
    let (temporary, store) = create_fixture();
    publish_schema_22_fixture(&store);
    let destination = temporary.path().join("destination");
    private_backup_destination(&destination);
    Hub {
        temporary,
        store,
        destination,
    }
}

impl Hub {
    fn request(&self) -> EncryptedBackupRequest<'_> {
        let mut request = EncryptedBackupRequest::new(&self.destination, PASSWORD);
        request.kdf = TEST_KDF;
        request.chunk_bytes = 4096;
        request
    }

    fn backup(&self) -> EncryptedBackupReport {
        create_encrypted_backup(&self.store, &self.request()).expect("backup")
    }

    /// An empty private folder for restores.
    fn restores(&self) -> PathBuf {
        let parent = self.temporary.path().join("restores");
        private_backup_destination(&parent);
        parent
    }
}

fn entries(directory: &Path) -> usize {
    fs::read_dir(directory).expect("listing").count()
}

#[test]
fn a_cancelled_restore_removes_its_decrypted_staging() {
    let hub = hub();
    let report = hub.backup();
    let parent = hub.restores();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let mut members = 0_u32;
    set_hook(move |stage, _| {
        if stage == "restore_member" {
            members += 1;
            // The catalogue is on disk by now, in plaintext.
            if members == 2 {
                flag.store(true, Ordering::SeqCst);
            }
        }
        HookAction::Continue
    });
    let result = restore_until_cancelled(&report.path, PASSWORD, &parent.join("restored"), &stop);
    clear_hook();
    assert!(matches!(result, Err(DataRecoveryError::Cancelled)), "{result:?}");
    assert_eq!(entries(&parent), 0, "no staging and no restored folder");
}

/// The check of the live packs before a backup ends when the run is stopped,
/// before it has judged every pack.
#[test]
fn a_stopped_run_ends_the_check_of_the_live_packs() {
    let hub = hub();
    let digest = reference_packs(&hub.store, [b"a referenced pack".to_vec()]).remove(0);
    let path = hub
        .store
        .packs_dir()
        .join("sha256")
        .join(format!("{digest}.sqlite.zst"));
    let stop = Arc::new(AtomicBool::new(false));
    assert!(hub.store.catalogue_check_unless(&stop).expect("whole packs"));
    fs::write(&path, b"a damaged pack 12").expect("damage at the same size");
    hub.store
        .catalogue_check_unless(&stop)
        .expect_err("a damaged referenced pack is refused");
    stop.store(true, Ordering::SeqCst);
    assert!(!hub.store.catalogue_check_unless(&stop).expect("stopped, not judged"));
}

/// Runs a backup through the scratch path whose cancel flag is set when
/// `stage` is reached first; returns the stages that ran.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn cancelled_at(stage: &'static str) -> Vec<String> {
    let hub = hub();
    // Enough rows that the copy takes several batches and the rebuild asks
    // the flag many times.
    hub.store
        .open()
        .unwrap()
        .execute_batch(
            "CREATE TABLE stopped_run_rows(id INTEGER PRIMARY KEY, body BLOB NOT NULL);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000)
             INSERT INTO stopped_run_rows(body) SELECT randomblob(200) FROM n;",
        )
        .expect("rows");
    let scratch = hub.temporary.path().join("scratch");
    private_backup_destination(&scratch);
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let stages = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = Rc::clone(&stages);
    force_scratch_above(Some(0));
    set_hook(move |reached, _| {
        seen.borrow_mut().push(reached.to_owned());
        if reached == stage {
            flag.store(true, Ordering::SeqCst);
        }
        HookAction::Continue
    });
    let mut request = hub.request();
    request.scratch_directory = Some(&scratch);
    request.cancel = Some(stop);
    let result = create_encrypted_backup(&hub.store, &request);
    clear_hook();
    assert!(matches!(result, Err(DataRecoveryError::Cancelled)), "{stage}: {result:?}");
    assert_eq!(entries(&scratch), 0, "{stage}: no working copy is left");
    assert_eq!(entries(&hub.destination), 0, "{stage}: no partial is left");
    let pins: i64 = hub
        .store
        .open()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM backup_pack_pins", [], |row| row.get(0))
        .unwrap();
    assert_eq!(pins, 0, "{stage}: no pin is left");
    stages.take()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_backup_cancelled_in_the_catalogue_copy_stops_at_the_next_batch() {
    let stages = cancelled_at("catalogue_step");
    let batches = stages.iter().filter(|stage| *stage == "catalogue_step").count();
    assert_eq!(batches, 1, "{stages:?}");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_backup_cancelled_in_the_rebuild_never_reaches_a_sealed_catalogue() {
    let stages = cancelled_at("catalogue_rebuild");
    assert!(stages.iter().any(|stage| stage == "catalogue_rebuild"), "{stages:?}");
    assert!(!stages.iter().any(|stage| stage == "catalogue_sealed"), "{stages:?}");
}

/// The command in a process of its own: SIGTERM in the middle of a restore,
/// with the password from standard input as a script sends it.
#[test]
fn a_restore_command_told_to_stop_unwinds_before_it_ends() {
    let module = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, rest)| rest);
    let mut child = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            &format!("{module}::a_restore_command_told_to_stop_child"),
            "--ignored",
            "--test-threads=1",
            "--nocapture",
        ])
        .env(CHILD_ENV, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("child");
    child
        .stdin
        .take()
        .expect("child input")
        .write_all(format!("{PASSWORD}\n").as_bytes())
        .expect("password");
    let output = child.wait_with_output().expect("child ends");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("STOPPED CLEANLY"),
        "the signal ended the process before the restore cleaned up: {:?}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "run in its own process by a_restore_command_told_to_stop_unwinds_before_it_ends"]
fn a_restore_command_told_to_stop_child() {
    if std::env::var_os(CHILD_ENV).is_none() {
        return;
    }
    let password = read_recovery_password(false).expect("password from standard input");
    let hub = hub();
    let report = hub.backup();
    let parent = hub.restores();
    let mut members = 0_u32;
    set_hook(move |stage, _| {
        if stage == "restore_member" {
            members += 1;
            if members == 2 {
                rustix::process::kill_process(
                    rustix::process::getpid(),
                    rustix::process::Signal::TERM,
                )
                .expect("signal");
                let deadline = Instant::now() + Duration::from_secs(10);
                while !StoppableRun::begin().flag().load(Ordering::SeqCst)
                    && Instant::now() < deadline
                {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
        HookAction::Continue
    });
    let result = restore_encrypted_backup(&report.path, &password, &parent.join("restored"));
    clear_hook();
    assert!(matches!(result, Err(DataRecoveryError::Cancelled)), "{result:?}");
    assert_eq!(entries(&parent), 0, "no decrypted staging is left");
    println!("STOPPED CLEANLY");
}
