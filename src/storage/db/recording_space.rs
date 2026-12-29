// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs::File,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

use rustix::fs::{Mode, OFlags, fstat, openat};

use crate::protocol::ProtocolLimits;

use super::{HubStore, open_directory_path_nofollow};

// The database, WAL and open session rows must still have space to grow if
// another task fills the volume. Only an admitted, continuous polling run owns
// this anonymous allocation. The kernel also releases it on abnormal exit.
#[derive(Debug, Default)]
pub(super) struct RecordingSpace {
    file: Option<File>,
    // Hold half for a second burst if the first release left room to write.
    half_released: bool,
    next_attempt: Option<Instant>,
    /// While the reserve is held: the earliest next free-space probe.
    next_release_check: Option<Instant>,
}

impl RecordingSpace {
    const BYTES: u64 = 32 * 1024 * 1024;
    const HALF: u64 = Self::BYTES / 2;
    const RELEASE_BELOW: u64 = 8 * 1024 * 1024;
    const RECHECK: Duration = Duration::from_secs(60);
    // Probing on every write costs a syscall per frame. One second still
    // releases the reserve long before a full volume, unlike the 60 s recheck.
    const RELEASE_CHECK: Duration = Duration::from_secs(1);

    /// Whether a held reserve is due its free-space probe; arms the next one.
    fn release_check_due(&mut self, now: Instant) -> bool {
        // While under pressure, check each write. A second burst can use
        // the newly freed space within the normal one-second probe interval.
        if self.file.is_none() || self.half_released {
            return true;
        }
        if self.next_release_check.is_some_and(|at| at > now) {
            return false;
        }
        self.next_release_check = Some(now + Self::RELEASE_CHECK);
        true
    }

    fn allocate(database: &Path) -> std::io::Result<File> {
        let directory = open_directory_path_nofollow(
            database
                .parent()
                .ok_or_else(|| std::io::Error::other("catalogue has no parent"))?,
        )?;
        // Do not create a named path that could be confused with evidence or
        // reused by another process after a crash. A sparse length is no reserve.
        let file = File::from(openat(
            &directory,
            ".",
            OFlags::TMPFILE | OFlags::EXCL | OFlags::RDWR | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?);
        Self::preallocate(&file)?;
        Ok(file)
    }

    fn preallocate(file: &File) -> std::io::Result<()> {
        rustix::fs::fallocate(file, rustix::fs::FallocateFlags::empty(), 0, Self::BYTES)?;
        let stat = fstat(file)?;
        if stat.st_nlink != 0 || file.metadata()?.blocks().saturating_mul(512) < Self::BYTES {
            return Err(std::io::Error::other("recorder space was not allocated"));
        }
        Ok(())
    }

    fn check(&mut self, database: &Path, now: Instant, may_allocate: bool) {
        let may_allocate = may_allocate && self.next_attempt.is_none_or(|at| at <= now);
        if self.file.is_none() && !may_allocate {
            return;
        }
        if !self.release_check_due(now) {
            return;
        }
        let Ok(available) = crate::data_recovery::available_bytes(database) else {
            return;
        };
        // Releasing is always allowed. Only the maintenance path may
        // replenish a partial reserve after the cooldown.
        if self.half_released && !may_allocate && available >= Self::RELEASE_BELOW {
            return;
        }
        self.update(database, now, available);
    }

    fn update(&mut self, database: &Path, now: Instant, available: u64) {
        if let Some(file) = &self.file {
            if available < Self::RELEASE_BELOW {
                // With no free blocks or a failed truncate, give back the
                // whole allocation immediately. Never create a named file.
                let keep_half =
                    !self.half_released && available > 0 && file.set_len(Self::HALF).is_ok();
                let released = if self.half_released || keep_half {
                    Self::HALF
                } else {
                    Self::BYTES
                };
                if !keep_half {
                    self.file = None;
                }
                self.half_released = keep_half;
                self.next_attempt = Some(now + Self::RECHECK);
                tracing::warn!(target:"recorder.capacity", available_bytes=available,
                    released_bytes=released, "released recorder reserve under storage pressure");
                return;
            }
            if !self.half_released {
                return;
            }
        }
        self.next_attempt = Some(now + Self::RECHECK);
        // Leave room for the recorder itself. Never take a working pack
        // publisher below its existing two-pack admission threshold.
        let publisher = ProtocolLimits::default()
            .max_uncompressed_pack_bytes
            .saturating_mul(2);
        if available < 4 * Self::BYTES
            || (available >= publisher && available - Self::BYTES < publisher)
        {
            return;
        }
        let result = if let Some(file) = &self.file {
            // Extend the same anonymous file. Never hold two reserves at once.
            Self::preallocate(file)
        } else {
            Self::allocate(database).map(|file| self.file = Some(file))
        };
        match result {
            Ok(()) => {
                self.half_released = false;
                self.next_attempt = None;
                self.next_release_check = None;
                tracing::info!(target:"recorder.capacity", reserved_bytes=Self::BYTES,
                    "prepared recorder reserve");
            }
            Err(error) => {
                if let Some(file) = &self.file
                    && file.set_len(Self::HALF).is_err()
                {
                    self.file = None;
                    self.half_released = false;
                }
                tracing::warn!(target:"recorder.capacity", kind=?error.kind(),
                    "recorder reserve unavailable");
            }
        }
    }
}

impl HubStore {
    /// Derive a run-scoped handle. Readers and other users of the original
    /// store never acquire the allocation, even in the same service.
    pub(crate) fn for_recording_run(&self, always_on: bool) -> Self {
        let mut store = self.clone();
        store.recording_space = always_on.then(std::sync::Arc::default);
        store.check_recording_space(true);
        store
    }

    pub(super) fn check_recording_space(&self, may_allocate: bool) {
        if let Some(space) = &self.recording_space
            && let Ok(mut space) = space.try_lock()
        {
            space.check(self.database_path(), Instant::now(), may_allocate);
        }
    }
}

#[cfg(test)]
mod recording_space_tests {
    use super::*;
    use crate::data_recovery::space_seam;
    use std::{collections::HashSet, fs};

    /// Answers the free-space question itself, so that a full or a small test
    /// volume does not decide the result.
    struct Room;

    impl Room {
        fn of(mebibytes: u64) -> Self {
            space_seam::set(move |_| Some(mebibytes * 1024 * 1024));
            Self
        }
    }

    impl Drop for Room {
        fn drop(&mut self) {
            space_seam::clear();
        }
    }

    #[test]
    fn a_small_volume_gets_no_recording_space() {
        let dir = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(dir.path()).unwrap();
        let _room = Room::of(64);
        let run = store.for_recording_run(true);
        let space = run.recording_space.as_ref().unwrap();
        assert!(space.lock().unwrap().file.is_none());
    }

    #[test]
    fn a_held_reserve_is_probed_at_most_once_a_second() {
        let dir = crate::private_tempdir().unwrap();
        let mut space = RecordingSpace::default();
        let now = Instant::now();
        assert!(space.release_check_due(now), "no reserve: never throttled");
        space.file = Some(RecordingSpace::allocate(&dir.path().join("db")).unwrap());
        assert!(space.release_check_due(now));
        assert!(!space.release_check_due(now + Duration::from_millis(999)));
        assert!(space.release_check_due(now + RecordingSpace::RELEASE_CHECK));
    }

    #[test]
    fn recording_space_is_anonymous_bounded_and_shared_only_inside_the_run() {
        let dir = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(dir.path()).unwrap();
        let names = || {
            fs::read_dir(dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<HashSet<_>>()
        };
        let before = names();
        let _room = Room::of(256);
        let windowed = store.for_recording_run(false);
        assert!(store.recording_space.is_none());
        assert!(windowed.recording_space.is_none());
        let run = store.for_recording_run(true);
        let clone = run.clone();
        let space = run.recording_space.as_ref().unwrap();
        assert!(std::sync::Arc::ptr_eq(
            space,
            clone.recording_space.as_ref().unwrap()
        ));
        let mut state = space.lock().unwrap();
        let file = state
            .file
            .as_ref()
            .expect("Linux lab supports anonymous reservation");
        let allocated = file.metadata().unwrap();
        assert_eq!(allocated.len(), RecordingSpace::BYTES);
        assert_eq!(allocated.nlink(), 0);
        assert!(allocated.blocks() * 512 >= RecordingSpace::BYTES);
        assert_eq!(before, names());
        let now = Instant::now();
        state.update(store.database_path(), now, 0);
        assert!(state.file.is_none());
        state.check(store.database_path(), now, true);
        assert!(
            state.file.is_none(),
            "never immediately consume emergency headroom"
        );
        let later = now + RecordingSpace::RECHECK;
        state.check(store.database_path(), later, false);
        assert!(
            state.file.is_none(),
            "intake cannot provision on the hot path"
        );
        state.check(store.database_path(), later, true);
        assert!(state.file.is_some());
        drop(state);
        drop(run);
        drop(clone);
        assert_eq!(before, names());
    }

    #[test]
    fn recording_space_survives_a_second_burst_and_rearms_only_on_maintenance() {
        let dir = crate::private_tempdir().unwrap();
        let db = dir.path().join("db");
        File::create(&db).unwrap();
        let _room = Room::of(256);
        let mut space = RecordingSpace::default();
        let now = Instant::now();
        let held = |s: &RecordingSpace| {
            s.file
                .as_ref()
                .map(|f| f.metadata().unwrap().len())
                .unwrap_or(0)
        };
        space.update(&db, now, 256 * 1024 * 1024);
        assert_eq!(held(&space), RecordingSpace::BYTES);
        space.update(&db, now, 5 * 1024 * 1024);
        assert_eq!(held(&space), RecordingSpace::BYTES / 2);
        assert!(space.release_check_due(now));
        assert!(space.release_check_due(now + Duration::from_millis(1)));
        space.check(&db, now + Duration::from_secs(1), true);
        assert_eq!(held(&space), RecordingSpace::BYTES / 2);
        let later = now + RecordingSpace::RECHECK;
        space.check(&db, later, false);
        assert_eq!(held(&space), RecordingSpace::BYTES / 2);
        space.check(&db, later, true);
        assert_eq!(held(&space), RecordingSpace::BYTES);
        let metadata = space.file.as_ref().unwrap().metadata().unwrap();
        assert_eq!(metadata.nlink(), 0);
        assert!(metadata.blocks() * 512 >= RecordingSpace::BYTES);
        space.update(&db, later, 5 * 1024 * 1024);
        space.update(&db, later, 0);
        assert_eq!(held(&space), 0);
        assert!(space.file.is_none());
        space.check(&db, later, true);
        assert!(space.file.is_none());
    }

    #[test]
    fn recording_space_leaves_constrained_volumes_and_publication_margin_alone() {
        let dir = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(dir.path()).unwrap();
        let mut space = RecordingSpace::default();
        let floor = ProtocolLimits::default().max_uncompressed_pack_bytes * 2;
        for bytes in [
            0,
            RecordingSpace::BYTES * 4 - 1,
            floor,
            floor + RecordingSpace::BYTES - 1,
        ] {
            space.update(store.database_path(), Instant::now(), bytes);
            assert!(space.file.is_none());
        }
        space.update(
            store.database_path(),
            Instant::now(),
            floor + RecordingSpace::BYTES,
        );
        assert!(space.file.is_some());
        space.update(
            store.database_path(),
            Instant::now(),
            RecordingSpace::RELEASE_BELOW,
        );
        assert!(space.file.is_some());
        space.update(
            store.database_path(),
            Instant::now(),
            RecordingSpace::RELEASE_BELOW - 1,
        );
        assert!(space.half_released);
        assert_eq!(
            space.file.as_ref().unwrap().metadata().unwrap().len(),
            RecordingSpace::HALF
        );
        space.update(
            store.database_path(),
            Instant::now(),
            RecordingSpace::RELEASE_BELOW - 1,
        );
        assert!(space.file.is_none());
        assert!(!space.half_released);
    }
}
