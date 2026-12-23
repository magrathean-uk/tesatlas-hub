// SPDX-License-Identifier: AGPL-3.0-only

// The part of a supervised run that the Owner and the Fleet run share. Synthetic
// data only.

type RunTask = JoinHandle<Result<(), CollectorError>>;

/// A run over the two given tasks.
fn supervised_run_over(store: &HubStore, renewal: RunTask, terrain: RunTask) -> SupervisedRun {
    let lease = store
        .acquire_supervised_collector_lease(current_epoch_millis().expect("clock"))
        .expect("collector lease");
    let (wake, _wakes) = mpsc::channel(1);
    let (_sender, status) = watch::channel(TerrainStatus::new(false));
    let (renewal_shutdown, _renewal_stop) = oneshot::channel();
    SupervisedRun {
        terrain_worker: TerrainWorker {
            status,
            logged_phase: None,
            wake,
            initialized: None,
            start: None,
            stop: None,
            task: terrain,
        },
        renewal,
        renewal_shutdown: Some(renewal_shutdown),
        renewal_running: true,
        lease,
    }
}

/// A task that has ended without an error.
async fn ended_run_task() -> RunTask {
    let task: RunTask = tokio::spawn(async { Ok(()) });
    while !task.is_finished() {
        tokio::task::yield_now().await;
    }
    task
}

#[tokio::test]
async fn a_task_that_ends_during_the_start_is_reported_as_itself() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let running = || -> RunTask { tokio::spawn(std::future::pending()) };

    let store = HubStore::initialize(temporary.path().join("terrain")).expect("store");
    let run = supervised_run_over(&store, running(), ended_run_task().await);
    let result = run.check_tasks_running();
    assert!(matches!(result, Err(CollectorError::TerrainWorkerTask)), "{result:?}");
    run.renewal.abort();

    let store = HubStore::initialize(temporary.path().join("renewal")).expect("store");
    let run = supervised_run_over(&store, ended_run_task().await, running());
    let result = run.check_tasks_running();
    assert!(matches!(result, Err(CollectorError::SupervisedHeartbeatTask)), "{result:?}");

    let store = HubStore::initialize(temporary.path().join("both")).expect("store");
    let run = supervised_run_over(&store, running(), running());
    run.check_tasks_running().expect("both tasks run");
    run.renewal.abort();
}
