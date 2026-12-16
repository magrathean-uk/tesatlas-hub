// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use std::{
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

struct Paused(Child);

impl Drop for Paused {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Capacity;

impl Drop for Capacity {
    fn drop(&mut self) {
        space_seam::clear();
    }
}

const CHILD: &str = "TESATLAS_HUB_TEST_PAUSE_PLAINTEXT_RESTORE";

fn expect_full(source: &Path, target: &Path) {
    let _scope = Capacity;
    space_seam::set(|_| Some(0));
    assert!(matches!(
        restore_data_backup(source, target),
        Err(DataRecoveryError::InsufficientFreeSpace { available: 0, .. })
    ));
    assert!(!target.exists());
}

// The production copy holds its directory locks until SIGKILL. Only the
// space query is synthetic, so the test needs no mount or privileged user.
#[test]
fn plaintext_retry_reclaims_its_killed_copy_before_capacity() {
    if std::env::var_os(CHILD).is_some() {
        set_test_hook(|stage, path| {
            if stage == "restore_before_publish" {
                fs::write("paused.tmp", path.file_name().unwrap().as_encoded_bytes()).unwrap();
                fs::rename("paused.tmp", "paused").unwrap();
                thread::sleep(Duration::from_secs(120));
                panic!("fixture did not stop the restore");
            }
            TestHookAction::Continue
        });
        restore_data_backup(Path::new("generation"), Path::new("retry")).unwrap();
        panic!("restore never reached publication");
    }

    let (root, store) = create_fixture();
    let base = root.path();
    let source = base.join("generation");
    let completed = base.join("completed");
    let target = base.join("retry");
    create_data_backup(&store, &source).unwrap();
    restore_data_backup(&source, &completed).unwrap();
    let source_before = tree_snapshot(&source);
    let completed_before = tree_snapshot(&completed);
    let module = module_path!().split_once("::").unwrap().1;
    let mut child = Paused(
        Command::new(std::env::current_exe().unwrap())
            .current_dir(base)
            .args([
                "--exact",
                &format!("{module}::plaintext_retry_reclaims_its_killed_copy_before_capacity"),
            ])
            .env(CHILD, "1")
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(90);
    while !base.join("paused").exists() {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "restore exited early"
        );
        assert!(Instant::now() < deadline, "restore did not reach publish");
        thread::sleep(Duration::from_millis(20));
    }
    let stage = base.join(fs::read_to_string(base.join("paused")).unwrap());
    let payload = stage.join("data/hub.sqlite");
    assert!(payload.metadata().unwrap().len() > 0);
    let active_before = tree_snapshot(&stage);
    expect_full(&source, &target);
    assert_eq!(tree_snapshot(&stage), active_before);
    assert!(child.0.try_wait().unwrap().is_none());
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());

    // A different target must not claim this copy even with the same input.
    expect_full(&source, &base.join("different"));
    assert_eq!(tree_snapshot(&stage), active_before);
    // Even a real marker cannot authorise cleanup of a replacement tree,
    // or of the original after unrelated contents have appeared.
    let data = stage.join("data");
    let away = base.join("held-away");
    fs::rename(&data, &away).unwrap();
    private_backup_destination(&data);
    fs::copy(away.join("hub.sqlite"), &payload).unwrap();
    let replacement = tree_snapshot(&stage);
    expect_full(&source, &target);
    assert_eq!(tree_snapshot(&stage), replacement);
    fs::rename(&data, base.join("replacement")).unwrap();
    fs::rename(&away, &data).unwrap();
    let unrelated = data.join("notes");
    fs::write(&unrelated, b"keep me").unwrap();
    let before = tree_snapshot(&stage);
    expect_full(&source, &target);
    assert_eq!(tree_snapshot(&stage), before);
    fs::rename(&unrelated, base.join("saved-notes")).unwrap();

    let other = base.join("other-generation");
    create_data_backup(&store, &other).unwrap();
    expect_full(&other, &target);
    assert!(payload.exists());

    // Names, shape and copied files are not proof of ownership.
    let decoy = base.join(format!(
        ".teslatlas-encrypted-restore-{}.staging",
        Uuid::new_v4()
    ));
    private_backup_destination(&decoy);
    private_backup_destination(&decoy.join("data"));
    for entry in fs::read_dir(&stage).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), decoy.join(entry.file_name())).unwrap();
        }
    }
    fs::copy(&payload, decoy.join("data/hub.sqlite")).unwrap();
    let decoy_before = tree_snapshot(&decoy);

    let _scope = Capacity;
    space_seam::set(move |_| Some(if payload.exists() { 0 } else { u64::MAX }));
    restore_data_backup(&source, &target)
        .expect("retry fits only after reclaiming the killed copy");
    assert!(!stage.exists());
    assert_eq!(tree_snapshot(&source), source_before);
    assert_eq!(tree_snapshot(&completed), completed_before);
    assert_eq!(tree_snapshot(&decoy), decoy_before);
    assert_eq!(
        immutable_database_identity(&target).unwrap(),
        store.installation_id().unwrap()
    );
}
