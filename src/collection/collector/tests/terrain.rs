// SPDX-License-Identifier: AGPL-3.0-only

#[tokio::test]
async fn aborting_outer_collector_owner_aborts_terrain_worker() {
    struct DropSignal(Option<oneshot::Sender<()>>);

    impl Drop for DropSignal {
        fn drop(&mut self) {
            if let Some(signal) = self.0.take() {
                let _ = signal.send(());
            }
        }
    }

    let (outer_ready_tx, outer_ready_rx) = oneshot::channel();
    let (child_ready_tx, child_ready_rx) = oneshot::channel();
    let (child_dropped_tx, child_dropped_rx) = oneshot::channel();
    let outer = tokio::spawn(async move {
        let (wake, _wakes) = mpsc::channel(1);
        let (_initialized_tx, initialized) = oneshot::channel();
        let (start, _started) = oneshot::channel();
        let (stop, _stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let _drop_signal = DropSignal(Some(child_dropped_tx));
            let _ = child_ready_tx.send(());
            std::future::pending::<()>().await;
            Ok(())
        });
        let (_, status) = watch::channel(TerrainStatus::new(false));
        let _worker = TerrainWorker {
            status,
            logged_phase: None,
            wake,
            initialized: Some(initialized),
            start: Some(start),
            stop: Some(stop),
            task,
        };
        let _ = child_ready_rx.await;
        let _ = outer_ready_tx.send(());
        std::future::pending::<()>().await;
    });

    outer_ready_rx.await.expect("outer owns terrain worker");
    outer.abort();
    let _ = outer.await;
    tokio::time::timeout(Duration::from_secs(1), child_dropped_rx)
        .await
        .expect("terrain task abort is bounded")
        .expect("terrain task was dropped");
}

/// Both supervised runs check their background tasks here, so a terrain worker that
/// ends during the start is not reported as a stopped lease renewal.
#[tokio::test]
async fn an_ended_run_worker_is_named_by_its_own_error() {
    async fn ended() -> JoinHandle<Result<(), CollectorError>> {
        let task = tokio::spawn(async { Ok(()) });
        while !task.is_finished() {
            tokio::task::yield_now().await;
        }
        task
    }
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let (wake, _wakes) = mpsc::channel(1);
    let (_state, status) = watch::channel(TerrainStatus::new(false));
    let mut workers = RunWorkers {
        lease: store
            .acquire_supervised_collector_lease(current_epoch_millis().expect("clock"))
            .expect("lease"),
        heartbeat_task: tokio::spawn(std::future::pending()),
        heartbeat_shutdown: None,
        heartbeat_running: true,
        terrain: TerrainWorker {
            status,
            logged_phase: None,
            wake,
            initialized: None,
            start: None,
            stop: None,
            task: tokio::spawn(std::future::pending()),
        },
    };
    assert!(workers.check_running().is_ok());
    workers.terrain.task.abort();
    workers.terrain.task = ended().await;
    assert!(matches!(
        workers.check_running(),
        Err(CollectorError::TerrainWorkerTask)
    ));
    workers.heartbeat_task.abort();
    workers.heartbeat_task = ended().await;
    assert!(matches!(
        workers.check_running(),
        Err(CollectorError::SupervisedHeartbeatTask)
    ));
}

#[test]
fn terrain_trust_failures_have_stable_persisted_codes() {
    use crate::platform::private_directory::PrivateDirectoryError;

    assert_eq!(
        terrain_error_code(&TerrainCacheError::UntrustedRoot(
            PrivateDirectoryError::InvalidPath
        )),
        "untrusted_root"
    );
    assert_eq!(
        terrain_error_code(&TerrainCacheError::LockingUnsupported(
            std::io::Error::from_raw_os_error(1)
        )),
        "locking_unsupported"
    );
    assert_eq!(
        terrain_error_code(&TerrainCacheError::Store(Box::new(
            crate::db::StoreError::InvalidTerrainTileDigest
        ))),
        "store"
    );
    assert_eq!(
        terrain_error_code(&TerrainCacheError::UnprovenTile),
        "unproven_tile"
    );
}
