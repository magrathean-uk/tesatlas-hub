// SPDX-License-Identifier: AGPL-3.0-only

// The database, WAL and open session rows must still have space to grow if
// another task fills the volume. Only an admitted, continuous polling run owns
// this anonymous allocation. The kernel also releases it on abnormal exit.
#[derive(Debug, Default)]
struct RecordingSpace {
    file: Option<File>,
    next_attempt: Option<Instant>,
    /// While the reserve is held: the earliest next free-space probe.
    next_release_check: Option<Instant>,
}

impl RecordingSpace {
    const BYTES: u64 = 32 * 1024 * 1024;
    const RELEASE_BELOW: u64 = 8 * 1024 * 1024;
    const RECHECK: Duration = Duration::from_secs(60);
    // Probing on every write costs a syscall per frame. One second still
    // releases the reserve long before a full volume, unlike the 60 s recheck.
    const RELEASE_CHECK: Duration = Duration::from_secs(1);

    /// Whether a held reserve is due its free-space probe; arms the next one.
    fn release_check_due(&mut self, now: Instant) -> bool {
        if self.file.is_none() {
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
        rustix::fs::fallocate(&file, rustix::fs::FallocateFlags::empty(), 0, Self::BYTES)?;
        let stat = fstat(&file)?;
        if stat.st_nlink != 0 || file.metadata()?.blocks().saturating_mul(512) < Self::BYTES {
            return Err(std::io::Error::other("recorder space was not allocated"));
        }
        Ok(file)
    }

    fn check(&mut self, database: &Path, now: Instant, may_allocate: bool) {
        if self.file.is_none() && (!may_allocate || self.next_attempt.is_some_and(|at| at > now)) {
            return;
        }
        if !self.release_check_due(now) {
            return;
        }
        let Ok(volume) = rustix::fs::statvfs(database) else {
            return;
        };
        let available = volume.f_bavail.saturating_mul(volume.f_frsize);
        self.update(database, now, available);
    }

    fn update(&mut self, database: &Path, now: Instant, available: u64) {
        if self.file.is_some() {
            if available < Self::RELEASE_BELOW {
                self.file = None;
                self.next_attempt = Some(now + Self::RECHECK);
                tracing::warn!(target:"recorder.capacity", available_bytes=available,
                    released_bytes=Self::BYTES, "released recorder reserve under storage pressure");
            }
            return;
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
        match Self::allocate(database) {
            Ok(file) => {
                self.file = Some(file);
                self.next_attempt = None;
                tracing::info!(target:"recorder.capacity", reserved_bytes=Self::BYTES,
                    "prepared recorder reserve");
            }
            Err(error) => tracing::warn!(target:"recorder.capacity", kind=?error.kind(),
                "recorder reserve unavailable"),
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

    fn check_recording_space(&self, may_allocate: bool) {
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
        assert!(space.file.is_none());
    }
}
