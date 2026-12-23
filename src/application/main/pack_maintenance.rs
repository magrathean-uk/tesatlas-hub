// SPDX-License-Identifier: AGPL-3.0-only

/// Issue #51: the background pack reconciliation of one service run. Logs
/// its status and counts with diagnostic codes, never a digest or a path.
#[cfg(unix)]
fn log_pack_reconciliation(store: &HubStore, cancelled: &dyn Fn() -> bool) {
    use tesatlas_hub::db::PackReconciliationStatus as Status;
    tracing::info!(status = "running", "Hub pack reconciliation");
    let status = match store.reconcile_packs(cancelled) {
        Ok(report) if report.complete => Status::Completed(report),
        Ok(report) => Status::Incomplete(report),
        Err(error) => Status::Failed(error.to_string()),
    };
    match status {
        Status::Completed(report) | Status::Incomplete(report) => {
            let codes = report.codes().join(",");
            let fields = (
                report.final_names,
                report.unreferenced_finals,
                report.unclassified_finals,
                report.referenced_checked,
                report.missing_objects + report.not_regular_objects,
                report.size_mismatches,
                report.digest_mismatches,
            );
            let status = if report.complete { "completed" } else { "incomplete" };
            if codes.is_empty() {
                tracing::info!(status, final_names = fields.0, checked = fields.3, "Hub pack reconciliation");
            } else {
                tracing::warn!(
                    status,
                    codes = %codes,
                    final_names = fields.0,
                    unreferenced = fields.1,
                    unclassified = fields.2,
                    checked = fields.3,
                    missing = fields.4,
                    size_mismatches = fields.5,
                    digest_mismatches = fields.6,
                    "Hub pack reconciliation"
                );
            }
        }
        Status::Failed(error) => tracing::warn!(status = "failed", %error, "Hub pack reconciliation"),
        Status::Pending | Status::Running => {}
    }
}

/// How often the running service asks whether a replaced head has expired. The
/// question is one small catalogue read. It is short so that a reclaim finds
/// the gate free between two long rebuilds.
#[cfg(unix)]
const STORAGE_RECLAIM_POLL: Duration = Duration::from_secs(60);
/// The longest a service runs without a reclaim, which also frees the files no
/// expired head accounts for.
#[cfg(unix)]
const STORAGE_RECLAIM_SWEEP: Duration = Duration::from_secs(24 * 60 * 60);
/// The wait after a failed reclaim, so a damaged record is not retried at once.
#[cfg(unix)]
const STORAGE_RECLAIM_RETRY: Duration = Duration::from_secs(60 * 60);

/// Frees the packs of replaced heads while the service runs, until
/// `cancelled`. Every publication writes a whole new set of head-bound packs,
/// so without this the data folder grows by one history per publication. The
/// store decides what may go: retention, delete grace, download leases and
/// backup pins hold as they do for `storage-census --reclaim`.
#[cfg(unix)]
fn run_storage_reclaim(
    store: &HubStore,
    poll: Duration,
    sweep: Duration,
    cancelled: &dyn Fn() -> bool,
) {
    let mut last_reclaim = Instant::now();
    let mut wait = poll;
    while wait_unless_cancelled(wait, cancelled) {
        wait = poll;
        match store.reclaim_storage_if_due(last_reclaim.elapsed() >= sweep, cancelled) {
            Ok(None) => {}
            Ok(Some(report)) => {
                last_reclaim = Instant::now();
                tracing::info!(
                    reclaimed_files = report.reclaimed_files,
                    reclaimed_bytes = report.reclaimed_bytes,
                    remaining_bytes = report.after.total.bytes,
                    "Hub storage reclaim"
                );
            }
            Err(error) => {
                wait = STORAGE_RECLAIM_RETRY;
                tracing::warn!(%error, "Hub storage reclaim failed; it is tried again later");
            }
        }
    }
}

/// Waits for `wait`; `false` as soon as `cancelled` says so.
#[cfg(unix)]
fn wait_unless_cancelled(wait: Duration, cancelled: &dyn Fn() -> bool) -> bool {
    let started = Instant::now();
    loop {
        if cancelled() {
            return false;
        }
        let left = wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(500)));
    }
}

#[cfg(all(test, unix))]
mod storage_reclaim_tests {
    use super::*;
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;

    /// A synthetic Hub with one pack file no catalogue row names.
    fn hub_with_orphan() -> (tempfile::TempDir, HubStore, PathBuf) {
        let root = tempfile::tempdir().expect("synthetic Hub");
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private Hub");
        let store = HubStore::initialize(root.path()).expect("store");
        let objects = store.packs_dir().join("sha256");
        fs::create_dir_all(&objects).expect("pack objects");
        let orphan = objects.join(format!("{}.sqlite.zst", "0a".repeat(32)));
        fs::write(&orphan, [0x0a; 64]).expect("orphan pack");
        (root, store, orphan)
    }

    #[test]
    fn the_running_service_reclaims_when_its_sweep_is_due_and_stops_when_asked() {
        let (_root, store, orphan) = hub_with_orphan();
        let checks = Cell::new(0);
        run_storage_reclaim(&store, Duration::ZERO, Duration::ZERO, &|| {
            checks.set(checks.get() + 1);
            !orphan.exists() || checks.get() > 10
        });
        assert!(!orphan.exists(), "the running service never reclaimed");
    }

    #[test]
    fn the_running_service_leaves_the_store_alone_until_something_is_due() {
        let (_root, store, orphan) = hub_with_orphan();
        let checks = Cell::new(0);
        run_storage_reclaim(&store, Duration::ZERO, STORAGE_RECLAIM_SWEEP, &|| {
            checks.set(checks.get() + 1);
            checks.get() > 3
        });
        assert_eq!(checks.get(), 4);
        assert!(orphan.exists());
    }
}
