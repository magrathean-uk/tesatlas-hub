// SPDX-License-Identifier: AGPL-3.0-only

/// What the Owner run and the Fleet run start, watch and end in one and the same
/// way: the lease, its renewal and the terrain worker. Each run keeps its own order
/// of the start checks, its own loop and its own settlement of the credential.
struct SupervisedRun {
    terrain_worker: TerrainWorker,
    renewal: JoinHandle<Result<(), CollectorError>>,
    renewal_shutdown: Option<oneshot::Sender<()>>,
    renewal_running: bool,
    lease: SupervisedCollectorLease,
}

impl SupervisedRun {
    /// Start the renewal of `lease` and then the terrain worker, which waits for
    /// [`TerrainWorker::start`]. The renewal and the run share the guard's admission,
    /// loss fence and window. The sender sets the state that the lease reports.
    fn begin(
        store: &HubStore,
        config: &HubConfig,
        cursor_key: &CursorKey,
        write_guard: &RunWriteGuard,
        lease: SupervisedCollectorLease,
    ) -> (Self, watch::Sender<SupervisedCollectorState>) {
        let (state, state_rx) = watch::channel(SupervisedCollectorState::Active);
        let (renewal_shutdown, renewal_stop) = oneshot::channel();
        let renewal = tokio::spawn(supervised_test_scoped(
            run_supervised_collector_heartbeat_with(
                store.clone(),
                lease,
                state_rx,
                renewal_stop,
                SUPERVISED_COLLECTOR_HEARTBEAT_INTERVAL,
                Arc::new(SystemCollectorClock),
                write_guard.admission.clone(),
                write_guard.fence.clone(),
                write_guard.window().clone(),
            ),
        ));
        let terrain_worker = terrain_worker::spawn_terrain_worker(
            config.data_dir.clone(),
            config.terrain.clone(),
            cursor_key.clone(),
            write_guard.clone(),
            store.clone(),
        );
        let run = Self {
            terrain_worker,
            renewal,
            renewal_shutdown: Some(renewal_shutdown),
            renewal_running: true,
            lease,
        };
        (run, state)
    }

    /// Neither task may have ended before the run is ready. Each one that has is
    /// reported as itself.
    fn check_tasks_running(&self) -> Result<(), CollectorError> {
        if self.renewal.is_finished() {
            return Err(CollectorError::SupervisedHeartbeatTask);
        }
        if self.terrain_worker.task.is_finished() {
            return Err(CollectorError::TerrainWorkerTask);
        }
        Ok(())
    }

    /// [`fence_renewal_if_due`] for this run's renewal.
    async fn fence_renewal(
        &mut self,
        collection_result: &mut Result<(), CollectorError>,
        loss: &mut AdmissionLoss,
        unrecorded: bool,
    ) {
        fence_renewal_if_due(
            &mut self.renewal,
            &mut self.renewal_shutdown,
            &mut self.renewal_running,
            collection_result,
            loss,
            unrecorded,
        )
        .await;
    }

    /// The end of a run whose provider clients are gone: the terrain worker is
    /// stopped and joined, its outcome is merged and may fence the renewal, and
    /// [`finish_supervised_collector`] releases or keeps the lease.
    async fn finish(
        mut self,
        store: &HubStore,
        terrain_finished: bool,
        mut collection_result: Result<(), CollectorError>,
        stop: StopRecord,
        mut loss: AdmissionLoss,
        write_guard: &RunWriteGuard,
    ) -> Result<(), CollectorError> {
        let terrain_result = self.terrain_worker.shutdown(terrain_finished).await;
        loss.merge(&mut collection_result, terrain_result);
        fence_renewal_if_due(
            &mut self.renewal,
            &mut self.renewal_shutdown,
            &mut self.renewal_running,
            &mut collection_result,
            &mut loss,
            false,
        )
        .await;
        finish_supervised_collector(
            store,
            self.lease,
            collection_result,
            &mut self.renewal,
            self.renewal_shutdown,
            !self.renewal_running,
            stop,
            loss,
            write_guard.admission.as_deref(),
            &write_guard.replay_job,
        )
        .await
    }
}
