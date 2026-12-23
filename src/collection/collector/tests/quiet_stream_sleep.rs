// SPDX-License-Identifier: AGPL-3.0-only

// The Owner loop's sleep while its streams are quiet: the planned wait is kept, and an
// event, an ended run or work left by an earlier drain ends it at the drain deadline.
// Synthetic data on paused time; no network.

/// Run the iteration sleep over one stream from now, with `planned` ahead, and return
/// how long it lasted. `meanwhile` runs beside it.
async fn quiet_sleep_for(
    planned: Duration,
    prepare: impl FnOnce(&mut VehicleStreamRuntime, &mut StreamDrainResult),
    meanwhile: impl AsyncFnOnce(mpsc::Sender<StreamEvent>),
) -> Duration {
    let mut bed = PumpBed::new();
    let (mut streams, events) = idle_stream();
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    prepare(&mut streams[0], &mut pending);
    let store = bed.store.clone();
    let started = Instant::now();
    let mut budget = DrainBudget::new(started);
    budget.mark();
    let sleeping = end_iteration_sleep(
        StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut budget,
        },
        &mut bed.scheduler,
        planned,
        started,
        true,
    );
    let slept = async {
        sleeping.await.expect("no store fault");
        started.elapsed()
    };
    tokio::join!(slept, meanwhile(events)).0
}

fn assert_slept(actual: Duration, expected: Duration, label: &str) {
    assert!(
        actual >= expected && actual - expected <= Duration::from_millis(2),
        "{label}: slept {actual:?}, not {expected:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_quiet_stream_leaves_the_loop_asleep_for_its_planned_wait() {
    let slept = quiet_sleep_for(CONTROL_SETTINGS_REFRESH, |_, _| {}, async |_events| {
        sleep(CONTROL_SETTINGS_REFRESH).await;
    })
    .await;
    assert_slept(slept, CONTROL_SETTINGS_REFRESH, "a parked, silent car");
}

#[tokio::test(start_paused = true)]
async fn a_stream_with_work_ends_the_planned_wait_at_the_drain_deadline() {
    // An event other than telemetry wakes nobody: the look at the queue finds it.
    let slept = quiet_sleep_for(CONTROL_SETTINGS_REFRESH, |_, _| {}, async |events| {
        sleep(Duration::from_millis(250)).await;
        events
            .send(StreamEvent::VehicleOffline)
            .await
            .expect("queued");
        sleep(CONTROL_SETTINGS_REFRESH).await;
    })
    .await;
    assert_slept(slept, Duration::from_millis(300), "an event at +250 ms");

    // A run that has ended is settled by the loop's next pass.
    let slept = quiet_sleep_for(
        CONTROL_SETTINGS_REFRESH,
        |stream, _| stream.task = Some(tokio::spawn(async { Ok(()) })),
        async |_events| {},
    )
    .await;
    assert_slept(slept, K_STREAM_DRAIN_CAP, "an ended run");

    // So is what a drain during the iteration's own requests has found.
    let slept = quiet_sleep_for(
        CONTROL_SETTINGS_REFRESH,
        |_, pending| pending.transition = StreamAuthenticationTransition::Authenticated,
        async |_events| {},
    )
    .await;
    assert_slept(slept, K_STREAM_DRAIN_CAP, "work of an earlier drain");
}
