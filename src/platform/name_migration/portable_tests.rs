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

/// An earlier service that has not ended when the wait for its stop does.
#[derive(Default)]
struct LateStop {
    loaded: bool,
    disabled: bool,
    /// The label of the replacement, which an app with the current name disables.
    current_disabled: bool,
    /// The stop request takes effect at once, as it does once the job can end.
    stops: bool,
    /// `launchctl bootout` gives up while the job is still ending.
    bootout_fails: bool,
    calls: Vec<&'static str>,
}

impl Launchd for LateStop {
    fn loaded(&mut self, _: &str) -> io::Result<bool> {
        Ok(self.loaded)
    }
    fn disabled(&mut self, _: &str, label: &str) -> io::Result<bool> {
        Ok(if spelling::earlier(label).is_some() { self.current_disabled } else { self.disabled })
    }
    fn bootout(&mut self, _: &str) -> io::Result<()> {
        self.calls.push("bootout");
        if self.bootout_fails {
            return Err(io::Error::other("launchctl bootout failed (exit status: 36)"));
        }
        self.loaded = !self.stops;
        Ok(())
    }
    fn bootstrap(&mut self, _: &str, _: &Path) -> io::Result<()> {
        self.calls.push("bootstrap");
        self.loaded = true;
        Ok(())
    }
    fn disable(&mut self, service: &str) -> io::Result<()> {
        self.calls.push("disable");
        if spelling::earlier(service.rsplit('/').next().unwrap()).is_some() {
            self.current_disabled = true;
        } else {
            self.disabled = true;
        }
        Ok(())
    }
}

/// An installed earlier Hub whose service is loaded and does not end in time.
fn running_installation(home: &Path) -> (Layout, FolderMove, LateStop) {
    let (layout, folders) = portable_layout(home);
    fs::create_dir(&folders.earlier).unwrap();
    fs::write(folders.earlier.join("history"), b"kept").unwrap();
    let earlier = layout.plist(&spelling::earlier(&layout.label).unwrap());
    fs::create_dir_all(earlier.parent().unwrap()).unwrap();
    fs::write(earlier, b"earlier agent").unwrap();
    (layout, folders, LateStop { loaded: true, ..LateStop::default() })
}

/// The first attempt: refused, with nothing moved and the service still loaded.
fn stop_not_seen(layout: &Layout, folders: &FolderMove, launchd: &mut LateStop) {
    let report = prepare(layout, launchd);
    assert_eq!(report.status, Status::Failed, "{report:?}");
    assert!(!report.install && !report.start);
    assert_eq!(fs::read(folders.earlier.join("history")).unwrap(), b"kept");
    assert!(launchd.loaded);
    assert_eq!(launchd.calls, ["bootout"], "neither started again nor disabled");
    launchd.calls.clear();
}

/// The app's part and step 2; how many times the replacement was started.
fn finish(layout: &Layout, report: &Report) -> usize {
    assert_eq!(report.status, Status::Prepared, "{report:?}");
    assert!(report.install);
    fs::write(layout.plist(&layout.label), b"current agent").unwrap();
    let mut starts = 0;
    let done = complete(layout, report.start, || {
        starts += 1;
        Ok(())
    });
    assert_eq!(done.status, Status::Done, "{done:?}");
    assert!(read_note(&layout.data_root()).unwrap().is_none());
    starts
}

#[test]
fn migration_starts_the_replacement_when_the_earlier_stop_finishes_after_the_wait() {
    for bootout_fails in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let (layout, folders, mut launchd) = running_installation(home.path());
        launchd.bootout_fails = bootout_fails;
        stop_not_seen(&layout, &folders, &mut launchd);
        assert!(!folders.current.exists());

        launchd.loaded = false;
        let report = prepare(&layout, &mut launchd);
        assert_eq!(finish(&layout, &report), 1, "bootout_fails: {bootout_fails}");
        assert_eq!(launchd.calls, ["disable"], "only the earlier label is disabled");
        assert_eq!(fs::read(folders.current.join("history")).unwrap(), b"kept");
        assert_eq!(prepare(&layout, &mut launchd).status, Status::Nothing, "a later launch starts nothing");
    }
}

#[test]
fn migration_keeps_a_service_stopped_that_the_owner_disabled_after_the_wait() {
    // Also with a current folder in use, where the note is kept beside it.
    for current_in_use in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let (layout, folders, mut launchd) = running_installation(home.path());
        if current_in_use {
            fs::create_dir(&folders.current).unwrap();
            fs::write(folders.current.join("history"), b"current").unwrap();
        }
        stop_not_seen(&layout, &folders, &mut launchd);

        launchd.loaded = false;
        launchd.disabled = true;
        let report = prepare(&layout, &mut launchd);
        assert_eq!(launchd.calls, ["disable", "disable"], "the current label takes the disabled state");
        assert_eq!(finish(&layout, &report), 0, "current_in_use: {current_in_use}");
    }
}

/// launchd refuses to start a disabled label, so a start asked for here would
/// fail at every attempt and the hand-over would never finish.
#[test]
fn migration_finishes_with_a_stopped_replacement_when_only_its_label_was_disabled_after_the_wait() {
    for current_was_installed in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let (layout, folders, mut launchd) = running_installation(home.path());
        if current_was_installed {
            fs::write(layout.plist(&layout.label), b"current agent").unwrap();
        }
        stop_not_seen(&layout, &folders, &mut launchd);

        launchd.loaded = false;
        launchd.current_disabled = true;
        let report = prepare(&layout, &mut launchd);
        assert_eq!(finish(&layout, &report), 0, "current_was_installed: {current_was_installed}");
        assert!(launchd.current_disabled && !launchd.loaded);
        assert_eq!(fs::read(folders.current.join("history")).unwrap(), b"kept");
        assert_eq!(prepare(&layout, &mut launchd).status, Status::Nothing);
    }
}

#[test]
fn migration_does_not_restart_a_service_the_owner_disabled_when_the_move_is_deferred() {
    for current_label in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let (layout, folders, mut launchd) = running_installation(home.path());
        stop_not_seen(&layout, &folders, &mut launchd);
        launchd.loaded = false;
        launchd.disabled = !current_label;
        launchd.current_disabled = current_label;
        fs::create_dir(folders.earlier.join("data")).unwrap();
        let lock = fs::File::create(folders.earlier.join(LIFETIME_LOCK)).unwrap();
        flock(&lock, FlockOperation::LockExclusive).unwrap();
        assert_eq!(prepare(&layout, &mut launchd).status, Status::Deferred);
        assert!(launchd.calls.is_empty(), "{:?}", launchd.calls);
    }
}

#[test]
fn migration_asks_again_while_the_earlier_service_is_still_loaded() {
    let home = tempfile::tempdir().unwrap();
    let (layout, folders, mut launchd) = running_installation(home.path());
    stop_not_seen(&layout, &folders, &mut launchd);
    stop_not_seen(&layout, &folders, &mut launchd);
    assert!(!folders.current.exists());

    launchd.stops = true;
    let report = prepare(&layout, &mut launchd);
    assert_eq!(launchd.calls, ["bootout", "disable"]);
    assert_eq!(finish(&layout, &report), 1);
}

#[test]
fn migration_leaves_a_stopped_service_stopped() {
    let home = tempfile::tempdir().unwrap();
    let (layout, _, mut launchd) = running_installation(home.path());
    launchd.loaded = false;
    launchd.disabled = true;
    let report = prepare(&layout, &mut launchd);
    assert_eq!(finish(&layout, &report), 0);
}

#[test]
fn migration_reads_a_note_written_before_the_unfinished_stop_was_recorded() {
    let earlier = r#"{"serviceWasLoaded":true,"serviceWasDisabled":false,"currentWasInstalled":false}"#;
    let note: Note = serde_json::from_str(earlier).unwrap();
    assert!(note.service_was_loaded && !note.stop_unfinished);
    assert_eq!(serde_json::to_string(&note).unwrap(), earlier, "written as before once no stop is pending");
}
