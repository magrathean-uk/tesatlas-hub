// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use rustix::fs::{FlockOperation, flock};

struct Idle;

impl Launchd for Idle {
    fn loaded(&mut self, _: &str) -> io::Result<bool> {
        Ok(false)
    }
    fn disabled(&mut self, _: &str, _: &str) -> io::Result<bool> {
        Ok(false)
    }
    fn bootout(&mut self, _: &str) -> io::Result<()> {
        panic!("no loaded service")
    }
    fn bootstrap(&mut self, _: &str, _: &Path) -> io::Result<()> {
        panic!("no installed service")
    }
    fn disable(&mut self, _: &str) -> io::Result<()> {
        panic!("no installed service")
    }
}

fn portable_layout(home: &Path) -> (Layout, FolderMove) {
    let mut layout = Layout::production(home.to_owned(), "fixture".into());
    layout.other_folders.clear();
    let folders = layout.data_move().unwrap();
    fs::create_dir_all(folders.earlier.parent().unwrap()).unwrap();
    (layout, folders)
}

#[test]
fn migration_blocks_an_earlier_root_link_and_leaves_the_target_untouched() {
    let home = tempfile::tempdir().unwrap();
    let (layout, folders) = portable_layout(home.path());
    let target = home.path().join("relocated");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("history"), b"kept").unwrap();
    std::os::unix::fs::symlink(&target, &folders.earlier).unwrap();
    let report = prepare(&layout, &mut Idle);
    assert_eq!(report.status, Status::Failed, "{report:?}");
    assert_eq!(fs::read_link(&folders.earlier).unwrap(), target);
    assert_eq!(fs::read(target.join("history")).unwrap(), b"kept");
    assert_eq!(fs::read_dir(target).unwrap().count(), 1);
    assert!(!folders.current.exists());
}

#[test]
fn migration_allows_absent_earlier_root() {
    let home = tempfile::tempdir().unwrap();
    let (layout, folders) = portable_layout(home.path());
    assert_eq!(prepare(&layout, &mut Idle).status, Status::Nothing);
    assert!(!folders.current.exists());
    assert!(!folders.earlier.exists());
}

#[test]
fn migration_observes_the_configured_nested_catalogue_lock() {
    let home = tempfile::tempdir().unwrap();
    let (layout, folders) = portable_layout(home.path());
    let data = folders.earlier.join("custom/vehicle data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("hub.sqlite"), b"kept").unwrap();
    let lock = fs::File::create(data.join(crate::user_lifetime_lock::LOCK_FILE_NAME)).unwrap();
    flock(&lock, FlockOperation::LockExclusive).unwrap();
    let text = format!(
        "data_dir = '{}//./custom/vehicle data'\n",
        folders.earlier.display()
    );
    fs::write(folders.earlier.join("config.toml"), &text).unwrap();
    let report = prepare(&layout, &mut Idle);
    assert_eq!(report.status, Status::Deferred, "{report:?}");
    assert_eq!(fs::read(data.join("hub.sqlite")).unwrap(), b"kept");
    assert_eq!(
        fs::read_to_string(folders.earlier.join("config.toml")).unwrap(),
        text
    );
    assert!(!folders.current.exists());
    drop(lock);
    assert_eq!(prepare(&layout, &mut Idle).status, Status::Prepared);
    assert_eq!(
        fs::read(folders.current.join("custom/vehicle data/hub.sqlite")).unwrap(),
        b"kept"
    );
    assert!(!folders.earlier.exists());
}
