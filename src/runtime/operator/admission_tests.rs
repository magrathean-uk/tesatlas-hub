// SPDX-License-Identifier: AGPL-3.0-only

//! The locks an import holds, and how they are released.

use super::*;
use crate::collection::window::claim::{FileLock, LockMode};

fn exclusive(path: &Path) -> Option<FileLock> {
    FileLock::acquire(path, LockMode::Exclusive, false).expect("lock file")
}

/// A home and a Hub data folder, both private.
fn folders() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = crate::private_tempdir().expect("temp dir");
    let home = root.path().join("home");
    let data = root.path().join("data");
    for dir in [&home, &data] {
        private_dir(dir).expect("private folder");
    }
    (root, home, data)
}

/// A child that is just starting still holds a copy of each descriptor: a Hub
/// or a window that starts right after an import is not refused for it.
#[test]
fn a_finished_import_leaves_its_locks_free_while_copies_of_its_descriptors_live() {
    let (_root, home, data) = folders();
    let claim = HostClaim::default_path(&home);
    let window = WindowStore::new(&super::super::window_dir(&data)).lock_path();
    let held = admit_import(Some(&data), &home).expect("admitted");
    let copies = [
        held._claim.0.try_clone().expect("copy"),
        held._window.as_ref().expect("window lock").0.try_clone().expect("copy"),
    ];
    assert!(exclusive(&claim).is_none());
    assert!(exclusive(&window).is_none());
    drop(held);
    assert!(exclusive(&claim).is_some());
    assert!(exclusive(&window).is_some());
    drop(copies);
}

#[test]
fn a_window_that_is_held_refuses_the_import() {
    let (_root, home, data) = folders();
    let claim = HostClaim::default_path(&home);
    drop(admit_import(Some(&data), &home).expect("admitted"));
    let window = WindowStore::new(&super::super::window_dir(&data)).lock_path();
    for path in [&claim, &window] {
        let holder = exclusive(path).expect("free");
        assert_eq!(
            admit_import(Some(&data), &home).unwrap_err().code,
            Refusal::WindowActive.code()
        );
        drop(holder);
    }
    // The refusals left nothing locked.
    assert!(exclusive(&claim).is_some());
    assert!(exclusive(&window).is_some());
}

/// Releasing one shared lock does not release another holder's.
#[test]
fn one_shared_holder_that_lets_go_leaves_the_others_lock_in_place() {
    let (_root, home, _data) = folders();
    let path = home.join("shared.lock");
    let shared = || FileLock::acquire(&path, LockMode::Shared, false).expect("lock").expect("shared");
    let (first, second) = (shared(), shared());
    drop(first);
    assert!(exclusive(&path).is_none());
    drop(second);
    assert!(exclusive(&path).is_some());
}
