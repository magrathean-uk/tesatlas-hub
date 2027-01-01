// SPDX-License-Identifier: AGPL-3.0-only

//! What the schedule remembers across a restart: when the last attempt and the
//! last success happened, so a restart neither repeats a backup that is not
//! due nor skips one that is overdue. It holds times, failure tracking and a
//! generation identifier; never a password, a path or any content.

use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, open, openat, statat, unlinkat};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};

/// The state file's name inside the Hub data directory.
pub const STATE_FILE: &str = "backup-schedule.json";
const STATE_VERSION: u32 = 1;
// Written for a program that alerts the owner, even while the service is stopped.
// The retired Mac app read it; nothing in this repository does now.
const ALERTS_DIR: &str = "backup-failure-alerts";
const PENDING_SUFFIX: &str = ".pending";
const DELIVERED_SUFFIX: &str = ".delivered";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleState {
    #[serde(default)]
    pub version: u32,
    /// Start of the latest attempt, scheduled or manual (Unix milliseconds).
    #[serde(default)]
    pub last_attempt_ms: Option<i64>,
    /// Start of the latest successful run.
    #[serde(default)]
    pub last_success_ms: Option<i64>,
    /// The refusal code of the latest attempt; absent when it succeeded.
    #[serde(default)]
    pub last_failure_code: Option<String>,
    /// When the latest attempt failed, so a restart keeps the same retry
    /// wait. Left out of the file unless a failure is current: an earlier
    /// build refuses a field it does not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_failure_finished_ms: Option<i64>,
    /// Failed scheduled attempts since the last successful backup.
    #[serde(default)]
    pub consecutive_scheduled_failures: u32,
    /// Stable across retries and service restarts, so a reader can alert once.
    #[serde(default)]
    pub scheduled_failure_run_id: Option<uuid::Uuid>,
    /// Recovered runs still waiting to enter the alert outbox.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_failure_alerts: Vec<uuid::Uuid>,
    /// The generation the latest success wrote.
    #[serde(default)]
    pub last_generation: Option<String>,
    /// Why that success did not leave the destination as the keep count says:
    /// the operation's retention code. Left out of the file unless there is
    /// one, as `last_failure_finished_ms` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_retention_code: Option<String>,
    /// When an enabled schedule with no success yet was first started, so that
    /// `recording-check` can tell a schedule that never runs. Left out of the
    /// file once a backup succeeds, as `last_failure_finished_ms` is. An
    /// earlier build refuses it and plans as if no backup had run, which is
    /// true while it is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_since_ms: Option<i64>,
    /// The service last started with the schedule off, so a schedule that the
    /// configuration names now has not been taken up. Left out of the file while
    /// the schedule is on: an earlier build refuses it and then makes its next
    /// scheduled backup early.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub schedule_off: bool,
}

/// Reads the state, and fails on a missing or damaged file and on one of
/// another version. The last two are `InvalidData`, which opening never is.
pub fn read(path: &Path) -> std::io::Result<ScheduleState> {
    let file = File::open(path)?;
    // Recovered run IDs can accumulate while the outbox is unavailable.
    match serde_json::from_reader::<_, ScheduleState>(BufReader::new(file)) {
        Ok(state) if state.version == STATE_VERSION => Ok(state),
        _ => Err(std::io::ErrorKind::InvalidData.into()),
    }
}

/// Loads the state; a missing or damaged file is no state, so a
/// backup runs when it is next due rather than never.
pub fn load(path: &Path) -> ScheduleState {
    read(path).unwrap_or_else(|error| {
        if error.kind() == std::io::ErrorKind::InvalidData {
            tracing::warn!("the backup schedule state is unreadable or damaged; scheduling as if no backup had run");
        }
        ScheduleState::default()
    })
}

/// Writes the state atomically (a private temporary file, then a rename).
pub fn store(path: &Path, state: &ScheduleState) -> std::io::Result<()> {
    let mut state = state.clone();
    state.version = STATE_VERSION;
    let bytes = serde_json::to_vec(&state).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    File::open(parent)?.sync_all()
}

fn open_outbox(path: &Path) -> std::io::Result<File> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "backup alert outbox is not a real directory"));
    }
    Ok(File::from(open(path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?))
}

fn entry_type(outbox: &File, name: &str) -> std::io::Result<Option<FileType>> {
    match statat(outbox, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(FileType::from_raw_mode(stat.st_mode))),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// One durable pending file per run. A reader adds a sibling delivery receipt.
pub(super) fn queue_failure_alert(directory: &Path, run: uuid::Uuid) -> std::io::Result<()> {
    let alerts = directory.join(ALERTS_DIR);
    if let Err(error) = fs::DirBuilder::new().mode(0o700).create(&alerts)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(error);
    }
    let outbox = open_outbox(&alerts)?;
    // An earlier layout used run directories. Keep their delivery state.
    if entry_type(&outbox, &run.to_string())? == Some(FileType::Directory) {
        return Ok(());
    }
    let delivered = format!("{run}{DELIVERED_SUFFIX}");
    if entry_type(&outbox, &delivered)? == Some(FileType::RegularFile) {
        return Ok(());
    }
    let pending = format!("{run}{PENDING_SUFFIX}");
    match openat(&outbox, pending.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    ) {
        Ok(file) => File::from(file).sync_all()?,
        Err(Errno::EXIST) if entry_type(&outbox, &pending)? == Some(FileType::RegularFile) => {}
        Err(error) => return Err(error.into()),
    }
    outbox.sync_all()?;
    File::open(directory)?.sync_all()
}

/// Keep the active run's receipt across retries. Remove a retired run's
/// pending file before its receipt so a reader never sees it as undelivered.
pub(super) fn prune_delivered_alerts(directory: &Path, active: Option<uuid::Uuid>) -> std::io::Result<()> {
    let outbox = match open_outbox(&directory.join(ALERTS_DIR)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    for entry in Dir::read_from(&outbox)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().to_str() else { continue };
        let Some(stem) = name.strip_suffix(DELIVERED_SUFFIX) else { continue };
        let Ok(run) = stem.parse::<uuid::Uuid>() else { continue };
        if Some(run) == active || run.hyphenated().to_string() != stem
            || entry_type(&outbox, name)? != Some(FileType::RegularFile)
        {
            continue;
        }
        let pending = format!("{stem}{PENDING_SUFFIX}");
        if entry_type(&outbox, &pending)? == Some(FileType::RegularFile) {
            unlinkat(&outbox, pending.as_str(), AtFlags::empty())?;
            outbox.sync_all()?;
        }
        unlinkat(&outbox, name, AtFlags::empty())?;
    }
    outbox.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn backup_alerts_refuse_a_symlinked_or_non_directory_outbox() {
        let directory = tempfile::tempdir().expect("temporary data directory");
        let target = tempfile::tempdir().expect("temporary symlink target");
        let run = uuid::Uuid::new_v4();
        let pending = target.path().join(format!("{run}{PENDING_SUFFIX}"));
        let receipt = target.path().join(format!("{run}{DELIVERED_SUFFIX}"));
        fs::write(&pending, b"keep pending").unwrap();
        fs::write(&receipt, b"keep receipt").unwrap();
        let alerts = directory.path().join(ALERTS_DIR);
        symlink(target.path(), &alerts).unwrap();

        assert!(prune_delivered_alerts(directory.path(), None).is_err());
        assert!(queue_failure_alert(directory.path(), uuid::Uuid::new_v4()).is_err());
        assert_eq!(fs::read(&pending).unwrap(), b"keep pending");
        assert_eq!(fs::read(&receipt).unwrap(), b"keep receipt");
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 2);

        fs::remove_file(&alerts).unwrap();
        fs::write(&alerts, b"not a directory").unwrap();
        assert!(prune_delivered_alerts(directory.path(), None).is_err());
        assert!(queue_failure_alert(directory.path(), run).is_err());
        assert_eq!(fs::read(alerts).unwrap(), b"not a directory");
    }

    #[test]
    fn backup_alert_pruning_leaves_unexpected_entries_alone() {
        let directory = tempfile::tempdir().expect("temporary data directory");
        let alerts = directory.path().join(ALERTS_DIR);
        fs::create_dir(&alerts).unwrap();
        let linked_receipt = alerts.join(format!("{}{DELIVERED_SUFFIX}", uuid::Uuid::new_v4()));
        let receipt_directory = alerts.join(format!("{}{DELIVERED_SUFFIX}", uuid::Uuid::new_v4()));
        let unrelated = alerts.join("anything.delivered");
        let old_retired = alerts.join(format!("{}.retired", uuid::Uuid::new_v4()));
        fs::write(&unrelated, b"keep").unwrap();
        symlink(&unrelated, &linked_receipt).unwrap();
        fs::create_dir(&receipt_directory).unwrap();
        fs::write(receipt_directory.join("sentinel"), b"keep").unwrap();
        fs::create_dir(&old_retired).unwrap();

        let run = uuid::Uuid::new_v4();
        queue_failure_alert(directory.path(), run).unwrap();
        let pending = alerts.join(format!("{run}{PENDING_SUFFIX}"));
        let receipt = alerts.join(format!("{run}{DELIVERED_SUFFIX}"));
        fs::write(&receipt, []).unwrap();
        prune_delivered_alerts(directory.path(), None).unwrap();

        assert!(!pending.exists());
        assert!(!receipt.exists());
        assert!(fs::symlink_metadata(linked_receipt).unwrap().is_symlink());
        assert_eq!(fs::read(unrelated).unwrap(), b"keep");
        assert_eq!(fs::read(receipt_directory.join("sentinel")).unwrap(), b"keep");
        assert!(old_retired.is_dir());
    }

    #[test]
    fn backup_schedule_state_loads_a_large_alert_backlog() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(STATE_FILE);
        let pending_failure_alerts = (0..128).map(|_| uuid::Uuid::new_v4()).collect();
        let state = ScheduleState {
            pending_failure_alerts,
            ..ScheduleState::default()
        };

        store(&path, &state).unwrap();
        assert_eq!(load(&path).pending_failure_alerts, state.pending_failure_alerts);
    }

    #[test]
    fn backup_schedule_state_reports_directory_sync_failure() {
        if rustix::process::geteuid().as_raw() == 0 {
            return;
        }

        let directory = tempfile::tempdir().expect("temporary schedule directory");
        let path = directory.path().join(STATE_FILE);
        let state = ScheduleState {
            last_generation: Some("synthetic-generation".to_owned()),
            ..ScheduleState::default()
        };

        // Writes and renames remain possible, but opening the directory to sync it fails.
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o300))
            .expect("restrict schedule directory permissions");
        let result = store(&path, &state);
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700))
            .expect("restore schedule directory permissions");

        let error = result.expect_err("the directory sync error must be reported");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(load(&path).last_generation, state.last_generation);
    }
}
