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

    // A stop inside VACUUM INTO leaves both of these beside the input.
    for name in ["hub.sqlite.rebuilt", "hub.sqlite.rebuilt-journal"] {
        fs::copy(&payload, data.join(name)).unwrap();
    }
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

#[test]
fn plaintext_restore_reserves_catalogue_rebuild_space() {
    let (root, store) = create_fixture();
    let source = root.path().join("generation");
    let target = root.path().join("retry");
    create_data_backup(&store, &source).unwrap();
    let before = tree_snapshot(&source);
    let (manifest, _, _) = read_backup_envelope(&source).unwrap();
    let (count, payload) = manifest_totals(&manifest).unwrap();
    let block = allocation_block_bytes(root.path()).unwrap();
    let storage = member_storage_bytes(payload, count as u64, block).unwrap();
    let one_copy = staging_required_bytes(storage).unwrap();
    let _scope = Capacity;
    space_seam::set(move |_| Some(one_copy));
    let result = restore_data_backup(&source, &target);
    assert!(
        matches!(result, Err(DataRecoveryError::InsufficientFreeSpace { required, .. }) if required > one_copy),
        "{result:?}"
    );
    assert!(!target.exists());
    assert_eq!(tree_snapshot(&source), before);
}

#[test]
fn plaintext_backup_reserves_catalogue_rebuild_space() {
    let (root, store) = create_fixture();
    let target = root.path().join("generation");
    let (payload, count) = store
        .begin_backup_snapshot()
        .unwrap()
        .copy_admission()
        .unwrap();
    let block = allocation_block_bytes(root.path()).unwrap();
    let storage = member_storage_bytes(payload, count as u64, block).unwrap();
    let one_copy = staging_required_bytes(storage).unwrap();
    let _scope = Capacity;
    space_seam::set(move |_| Some(one_copy));
    let result = create_data_backup(&store, &target);
    assert!(
        matches!(result, Err(DataRecoveryError::InsufficientFreeSpace { required, .. }) if required > one_copy),
        "{result:?}"
    );
    assert!(!target.exists());
}

#[test]
fn plaintext_restore_rechecks_free_space_before_rebuild() {
    let (root, store) = create_fixture();
    let source = root.path().join("generation");
    let target = root.path().join("retry");
    create_data_backup(&store, &source).unwrap();
    let before = tree_snapshot(&source);
    let _scope = Capacity;
    let mut initial = true;
    space_seam::set(move |_| {
        Some(if std::mem::take(&mut initial) {
            u64::MAX
        } else {
            0
        })
    });
    let result = restore_data_backup(&source, &target);
    assert!(
        matches!(
            result,
            Err(DataRecoveryError::InsufficientFreeSpace { available: 0, .. })
        ),
        "{result:?}"
    );
    assert!(!target.exists());
    assert_eq!(tree_snapshot(&source), before);
}

#[test]
fn catalogue_rebuild_space_counts_only_one_additional_catalogue() {
    let block = 4096;
    assert_eq!(
        sealing_storage_bytes(100_000, 8, block, 20_000).unwrap(),
        member_storage_bytes(120_000, 9, block).unwrap()
    );
    for (payload, count, catalogue) in [(u64::MAX, 1, 1), (0, u64::MAX, 0), (1, 0, u64::MAX)] {
        assert!(matches!(
            sealing_storage_bytes(payload, count, block, catalogue),
            Err(DataRecoveryError::CapacityOverflow)
        ));
    }
}
