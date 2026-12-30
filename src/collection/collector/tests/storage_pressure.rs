// SPDX-License-Identifier: AGPL-3.0-only

#[tokio::test]
async fn a_failed_continuous_snapshot_leaves_one_alert_on_recovery() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.scheduler.continuous_recording = true;
            bed.list(vec![core_vehicle(1, "online")]).await;
            assert_eq!(bed.read_due().await.0, 1);
            bed.advance(Duration::from_secs(60));
            seam.set_tick_commit_fault(true);
            let failed = bed.wall();
            for wait in [5, 10] {
                let (reads, outcome) = bed.read_due().await;
                assert_eq!(reads, 1);
                assert!(matches!(outcome, TickOutcome::Failed));
                assert_eq!(bed.query::<i64>("SELECT count(*) FROM collection_gaps"), 0);
                bed.advance(Duration::from_secs(wait));
            }
            seam.set_tick_commit_fault(false);
            let recovered = bed.wall();
            let (reads, outcome) = bed.read_due().await;
            assert_eq!(reads, 1);
            assert!(matches!(
                outcome,
                TickOutcome::Committed { wrote: true, .. }
            ));
            bed.advance(Duration::from_secs(60));
            bed.read_due().await;
            let gaps = bed.store.collection_gaps(8).unwrap();
            assert_eq!(
                gaps.len(),
                1,
                "a failed snapshot cannot disappear on recovery"
            );
            assert_eq!(gaps[0].kind, "hub_down");
            assert_eq!(gaps[0].started_at_ms, failed);
            assert_eq!(gaps[0].ended_at_ms, Some(recovered));
            assert!(gaps[0].alert);
        })
        .await;
}

#[tokio::test]
async fn failed_snapshot_cannot_recover_on_another_cars_publication() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.scheduler.continuous_recording = true;
            bed.list(vec![core_vehicle(1, "online"), core_vehicle(2, "online")])
                .await;
            assert_eq!(bed.read_due().await.0, 2);
            let hub = bed.scheduler.vehicles[&core_id(1)].hub_id.unwrap();
            bed.advance(Duration::from_secs(60));
            let failed = bed.wall();
            for (car, fail) in [(1, true), (2, false), (1, false)] {
                seam.set_tick_commit_fault(fail);
                bed.scheduler.begin_tick();
                let item = bed.read_item(car, parked_fields());
                let batch = TickBatch {
                    snapshots: vec![item],
                    ..TickBatch::default()
                };
                let outcome = bed.commit(batch).await;
                if fail {
                    assert!(matches!(outcome, TickOutcome::Failed));
                } else {
                    assert!(matches!(
                        outcome,
                        TickOutcome::Committed { wrote: true, .. }
                    ));
                }
                let gaps = bed.store.collection_gaps(8).unwrap();
                if fail || car == 2 {
                    assert!(
                        gaps.is_empty(),
                        "publishing both cars cannot close car one's loss"
                    );
                } else {
                    assert_eq!(gaps.len(), 1);
                    assert_eq!(gaps[0].vehicle_id, Some(hub));
                    assert_eq!(gaps[0].started_at_ms, failed);
                    assert_eq!(gaps[0].ended_at_ms, Some(bed.wall()));
                }
                bed.advance(Duration::from_secs(5));
            }
        })
        .await;
}

#[tokio::test]
async fn store_backoff_accounts_for_a_due_active_car_even_without_a_second_poll() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.scheduler.continuous_recording = true;
            bed.list(vec![
                core_vehicle(1, "online"),
                core_vehicle(2, "online"),
                core_vehicle(3, "asleep"),
            ])
            .await;
            bed.scheduler.begin_tick();
            let mut charging = parked_fields();
            charging["charge_state"]["charging_state"] = json!("Charging");
            let start = TickBatch {
                snapshots: vec![
                    bed.read_item(1, parked_fields()),
                    bed.read_item(2, charging.clone()),
                ],
                ..TickBatch::default()
            };
            assert!(matches!(
                bed.commit(start).await,
                TickOutcome::Committed { wrote: true, .. }
            ));
            let charge_hub = bed.scheduler.vehicles[&core_id(2)].hub_id.unwrap();
            assert_eq!(
                bed.scheduler.vehicles[&core_id(2)].phase,
                PollPhase::Charging
            );
            seam.set_tick_commit_fault(true);
            bed.advance(Duration::from_secs(1));
            bed.scheduler.begin_tick();
            let failed = TickBatch {
                snapshots: vec![bed.read_item(1, parked_fields())],
                ..TickBatch::default()
            };
            assert!(matches!(bed.commit(failed).await, TickOutcome::Failed));
            // A continuing storage outage withholds requests for the entire
            // account. No synthetic response arrives for car two in this time.
            bed.scheduler.account.wait =
                Some((bed.now() + Duration::from_secs(210), WaitReason::Store));
            bed.advance(Duration::from_secs(180));
            let missed = bed.wall();
            let store_wait = bed.scheduler.account.wait;
            for reason in [
                WaitReason::RateLimited,
                WaitReason::TeslaUnreachable,
                WaitReason::AuthWait,
            ] {
                bed.scheduler.account.wait = Some((bed.now() + Duration::from_secs(30), reason));
                assert!(bed.scheduler.due_vehicles(bed.now()).is_empty());
                assert!(!bed.scheduler.failed_snapshots.contains_key(&core_id(2)));
            }
            bed.scheduler.account.wait = store_wait;
            assert!(bed.scheduler.due_vehicles(bed.now()).is_empty());
            assert!(!bed.scheduler.failed_snapshots.contains_key(&core_id(3)));
            seam.set_tick_commit_fault(false);
            bed.advance(Duration::from_secs(31));
            let resumed = bed.wall();
            bed.scheduler.begin_tick();
            let recovered = TickBatch {
                snapshots: vec![
                    bed.read_item(1, parked_fields()),
                    bed.read_item(2, charging),
                ],
                ..TickBatch::default()
            };
            assert!(matches!(
                bed.commit(recovered).await,
                TickOutcome::Committed { wrote: true, .. }
            ));
            let gaps = bed.store.collection_gaps(8).unwrap();
            assert_eq!(
                gaps.len(),
                2,
                "the missed active poll and the failed write both need coverage"
            );
            let gap = gaps
                .iter()
                .find(|g| g.vehicle_id == Some(charge_hub))
                .unwrap();
            assert_eq!(gap.kind, "hub_down");
            assert!(gap.started_at_ms <= missed);
            assert_eq!(gap.ended_at_ms, Some(resumed));
            assert!(gap.alert);
        })
        .await;
}

fn moving_or_charging_poll(bed: &mut TickBed, car: u64, time: i64) -> SnapshotItem {
    let mut fields = parked_fields();
    fields["drive_state"]["timestamp"] = json!(time);
    fields["drive_state"]["latitude"] = json!(51.0);
    fields["drive_state"]["longitude"] = json!(-2.0);
    fields["charge_state"]["timestamp"] = json!(time);
    fields["charge_state"]["battery_level"] = json!(55);
    if car == 1 {
        fields["drive_state"]["shift_state"] = json!("D");
        fields["drive_state"]["speed"] = json!(25);
    } else {
        fields["charge_state"]["charging_state"] = json!("Charging");
        fields["charge_state"]["charge_energy_added"] = json!(0.5);
        fields["charge_state"]["charger_power"] = json!(7);
    }
    bed.read_item(car, fields)
}

#[tokio::test]
async fn busy_begin_keeps_the_next_buffered_charge_poll_within_one_retry_interval() {
    let mut bed = TickBed::owner();
    bed.scheduler.continuous_recording = true;
    bed.scheduler.timing.charging = Duration::from_secs(3);
    bed.list(vec![core_vehicle(2, "online")]).await;
    let poll = |bed: &mut TickBed| {
        bed.scheduler.begin_tick();
        let now = bed.wall();
        let mut batch = TickBatch::default();
        batch.admit_snapshot(moving_or_charging_poll(bed, 2, now), bed.now());
        batch
    };
    let first = poll(&mut bed);
    assert!(matches!(
        bed.commit(first).await,
        TickOutcome::Committed { wrote: true, .. }
    ));
    // A fourth failed BEGIN normally waits 40-80 s. There is still room
    // to retain the unplug and the reconnect, 19 s apart in the replay.
    bed.advance(Duration::from_secs(40));
    bed.scheduler.account.store_failures = 3;
    let next = poll(&mut bed);
    let now = bed.now();
    let blocked = rusqlite::Connection::open(bed.store.database_path()).unwrap();
    blocked.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(bed.commit(next).await, TickOutcome::Failed));
    blocked.execute_batch("ROLLBACK").unwrap();
    assert_eq!(bed.scheduler.held_polls.len(), 1);
    assert_eq!(bed.scheduler.account.store_failures, 4);
    assert_eq!(
        bed.scheduler.account.wait,
        Some((now + Duration::from_secs(10), WaitReason::Store)),
        "busy writer hid the next charging poll"
    );
}

#[test]
fn busy_writer_keeps_two_cars_polling_through_a_long_charge_interruption() {
    let mut bed = TickBed::owner();
    bed.scheduler.continuous_recording = true;
    bed.scheduler.timing.charging = Duration::from_secs(10);
    // A long, refused BEGIN overlaps a disconnect and a reconnect. Each
    // subsequent poll is an independent reply, even if fields repeat.
    for round in 1..=33 {
        let now = bed.now();
        let mut batch = TickBatch::default();
        for car in [1, 2] {
            let mut fields = parked_fields();
            fields["charge_state"]["charging_state"] = if car == 2 && round == 16 {
                json!("Disconnected")
            } else {
                json!("Charging")
            };
            batch.admit_snapshot(
                SnapshotItem {
                    vehicle: core_vehicle(car, "online"),
                    snapshot: VehicleData::for_test(car, fields),
                    received_at_ms: round * 10_000,
                },
                now,
            );
        }
        let scheduler = &mut bed.scheduler;
        scheduler.begin_tick();
        let tick = scheduler.take_tick();
        scheduler.prepend_held_polls(&mut batch);
        assert_eq!(batch.retried, (round as usize - 1) * 2);
        let error = CollectorError::Store(StoreError::Begin(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(if round == 33 {
                rusqlite::ffi::SQLITE_FULL
            } else {
                rusqlite::ffi::SQLITE_BUSY
            }),
            None,
        )));
        scheduler.failed_capture_tick(tick, batch, now, Some(&error));
        let (until, why) = scheduler.account.wait.unwrap();
        assert_eq!(why, WaitReason::Store);
        if round < 32 {
            assert!(
                until <= now + Duration::from_secs(10),
                "charging stalled at {round}"
            );
        } else {
            assert!(until > now + Duration::from_secs(10));
        }
        assert_eq!(scheduler.held_polls.len(), round.min(32) as usize * 2);
        bed.advance(Duration::from_secs(10));
    }
    for car in [1, 2] {
        let times: Vec<_> = bed
            .scheduler
            .held_polls
            .iter()
            .filter(|poll| poll.item.vehicle.id == core_id(car))
            .map(|poll| poll.item.received_at_ms)
            .collect();
        assert_eq!(times, (1..=32).map(|n| n * 10_000).collect::<Vec<_>>());
    }
}

#[test]
fn busy_charging_retry_preserves_capacity_cadence_and_provider_waits() {
    for (car, count, cadence, code, expected) in [
        (2, 7, 3, rusqlite::ffi::SQLITE_BUSY, 10),
        (2, 8, 3, rusqlite::ffi::SQLITE_BUSY, 10),
        (2, 31, 3, rusqlite::ffi::SQLITE_BUSY, 10),
        (2, 32, 3, rusqlite::ffi::SQLITE_BUSY, 40),
        (2, 8, 3, rusqlite::ffi::SQLITE_FULL, 40),
        (2, 1, 25, rusqlite::ffi::SQLITE_BUSY, 25),
        (1, 1, 3, rusqlite::ffi::SQLITE_BUSY, 40),
        (2, 1, 3, rusqlite::ffi::SQLITE_FULL, 40),
    ] {
        let mut bed = TickBed::owner();
        let now = bed.now();
        let scheduler = &mut bed.scheduler;
        scheduler.continuous_recording = true;
        scheduler.timing.charging = Duration::from_secs(cadence);
        let error = CollectorError::Store(StoreError::Begin(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(code),
            None,
        )));
        let mut batch = TickBatch::default();
        for index in 0..count {
            let mut fields = parked_fields();
            if car == 2 && index == 0 {
                fields["charge_state"]["charging_state"] = json!("Charging");
            }
            batch.admit_snapshot(
                SnapshotItem {
                    vehicle: core_vehicle(car, "online"),
                    snapshot: VehicleData::for_test(car, fields),
                    received_at_ms: index,
                },
                now,
            );
        }
        batch.retried = batch.snapshots.len() - 1;
        scheduler.account.store_failures = 3;
        scheduler.begin_tick();
        let tick = scheduler.take_tick();
        scheduler.failed_capture_tick(tick, batch, now, Some(&error));
        assert_eq!(
            scheduler.account.wait,
            Some((now + Duration::from_secs(expected), WaitReason::Store))
        );
        assert_eq!(scheduler.held_polls.len(), count as usize);
        let limit = Some((now + Duration::from_secs(300), WaitReason::RateLimited));
        scheduler.account.wait = limit;
        scheduler.begin_tick();
        let tick = scheduler.take_tick();
        let mut fresh = TickBatch::default();
        fresh.admit_snapshot(
            SnapshotItem {
                vehicle: core_vehicle(car, "online"),
                snapshot: VehicleData::for_test(car, parked_fields()),
                received_at_ms: count,
            },
            now,
        );
        scheduler.prepend_held_polls(&mut fresh);
        scheduler.failed_capture_tick(tick, fresh, now, Some(&error));
        assert_eq!(scheduler.account.wait, limit);
        let limit = if code == rusqlite::ffi::SQLITE_FULL {
            8
        } else {
            32
        };
        assert_eq!(scheduler.held_polls.len(), (count as usize + 1).min(limit));
    }
}

#[tokio::test]
async fn full_volume_recovers_before_sleep_without_another_poll() {
    recover_before_sleep(false).await;
}

#[tokio::test]
async fn busy_writer_recovers_both_polls_before_sleep_without_another_poll() {
    recover_before_sleep(true).await;
}

async fn recover_before_sleep(busy_writer: bool) {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            if busy_writer {
                shorten_busy_timeout(&bed.store);
            }
            bed.scheduler.continuous_recording = true;
            bed.list(vec![core_vehicle(1, "online"), core_vehicle(2, "online")])
                .await;
            bed.scheduler.begin_tick();
            let now = bed.wall();
            let initial = TickBatch {
                snapshots: vec![
                    moving_or_charging_poll(&mut bed, 1, now),
                    moving_or_charging_poll(&mut bed, 2, now),
                ],
                ..TickBatch::default()
            };
            assert!(matches!(
                bed.commit(initial).await,
                TickOutcome::Committed { wrote: true, .. }
            ));

            bed.advance(Duration::from_secs(3));
            bed.scheduler.begin_tick();
            let mut batch = TickBatch::default();
            let time = bed.wall() - 27;
            for car in [1, 2] {
                batch.admit_snapshot(moving_or_charging_poll(&mut bed, car, time), bed.now());
            }
            let blocked = busy_writer.then(|| {
                let db = rusqlite::Connection::open(bed.store.database_path()).unwrap();
                db.execute_batch("BEGIN IMMEDIATE").unwrap();
                db
            });
            seam.tick_volume_full.store(!busy_writer, Ordering::SeqCst);
            assert!(matches!(bed.commit(batch).await, TickOutcome::Failed));
            if let Some(db) = blocked {
                db.execute_batch("ROLLBACK").unwrap();
                seam.tick_volume_full.store(true, Ordering::SeqCst);
            }
            bed.advance(Duration::from_secs(120));
            // The first discovery can hit the same storage fault. No car
            // should have to wake up to supply another full response.
            let asleep = || vec![core_vehicle(1, "asleep"), core_vehicle(2, "asleep")];
            assert!(matches!(bed.list(asleep()).await, TickOutcome::Failed));
            assert_eq!(bed.scheduler.held_polls.len(), 2);
            seam.tick_volume_full.store(false, Ordering::SeqCst);
            // A different rollback on recovery must leave the pending
            // replies intact, without duplicating them on the next try.
            bed.advance(Duration::from_secs(60));
            seam.set_tick_commit_fault(true);
            assert!(matches!(bed.list(asleep()).await, TickOutcome::Failed));
            assert_eq!(bed.scheduler.held_polls.len(), 2);
            seam.set_tick_commit_fault(false);
            bed.advance(Duration::from_secs(60));
            let sleep = bed.list(asleep()).await;
            assert!(matches!(sleep, TickOutcome::Committed { wrote: true, .. }));
            assert_eq!(
                bed.scheduler.held_polls.len(),
                0,
                "recovery depended on waking the cars"
            );
            for car in [1, 2] {
                let hub = bed.scheduler.vehicles[&core_id(car)].hub_id.unwrap();
                assert_eq!(bed.discovery_row(hub).unwrap().1, "asleep");
                let view = bed.store.collector_lifecycle_snapshot(hub).unwrap();
                assert_eq!(view.last_reach.as_deref(), Some("asleep"));
                let field = if car == 1 { "date_ms" } else { "timestamp_ms" };
                let seen: i64 = bed
                    .store
                    .open()
                    .unwrap()
                    .query_row(
                        "SELECT count(*) FROM (
                        SELECT row_json AS payload FROM lifecycle_open_rows WHERE vehicle_id=?1
                        UNION ALL
                        SELECT position_json FROM materialised_positions WHERE vehicle_id=?1
                        UNION ALL
                        SELECT sample_json FROM materialised_charge_samples WHERE vehicle_id=?1
                     ) WHERE json_extract(payload, ?2) = ?3",
                        rusqlite::params![hub.to_string(), format!("$.{field}"), time],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(seen, 1, "deferred sample for car {car}");
            }
            assert_eq!(bed.store.collection_gaps(8).unwrap().len(), 2);
            if let TickOutcome::Committed {
                report: Some(report),
                ..
            } = bed.list(asleep()).await
            {
                assert_eq!(report.observations_inserted, 0);
            }
        })
        .await;
}

#[tokio::test]
async fn full_volume_retries_each_cars_polls_once_on_its_own_recovery() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.scheduler.continuous_recording = true;
            bed.list(vec![core_vehicle(1, "online"), core_vehicle(2, "online")])
                .await;
            bed.scheduler.begin_tick();
            let now = bed.wall();
            let initial = TickBatch {
                snapshots: vec![
                    moving_or_charging_poll(&mut bed, 1, now),
                    moving_or_charging_poll(&mut bed, 2, now),
                ],
                ..TickBatch::default()
            };
            assert!(matches!(
                bed.commit(initial).await,
                TickOutcome::Committed { wrote: true, .. }
            ));

            // The charging car loses a commit. Both cars are affected on
            // the next attempt. Their replies predate receipt by 27 ms.
            seam.tick_volume_full.store(true, Ordering::SeqCst);
            let mut lost = Vec::new();
            for (seconds, cars) in [(3, &[2_u64][..]), (9, &[1, 2][..])] {
                bed.advance(Duration::from_secs(seconds));
                bed.scheduler.begin_tick();
                let mut batch = TickBatch::default();
                let time = bed.wall() - 27;
                for &car in cars {
                    lost.push((car, time));
                    batch.admit_snapshot(moving_or_charging_poll(&mut bed, car, time), bed.now());
                }
                assert!(matches!(bed.commit(batch).await, TickOutcome::Failed));
            }
            assert_eq!(bed.query::<i64>("SELECT count(*) FROM collection_gaps"), 0);
            seam.tick_volume_full.store(false, Ordering::SeqCst);
            for (car, inserted) in [(1, 2), (2, 3), (1, 1), (2, 1)] {
                bed.advance(Duration::from_secs(11));
                bed.scheduler.begin_tick();
                let mut batch = TickBatch::default();
                let time = bed.wall() - 27;
                batch.admit_snapshot(moving_or_charging_poll(&mut bed, car, time), bed.now());
                let TickOutcome::Committed {
                    report: Some(report),
                    ..
                } = bed.commit(batch).await
                else {
                    panic!("expected durable recovery");
                };
                assert_eq!(
                    report.observations_inserted, inserted,
                    "missing poll for car {car}"
                );
                assert_eq!(report.observations_already_present, 0);
            }
            assert_eq!(bed.store.collection_gaps(8).unwrap().len(), 2);
            for (car, time) in lost {
                let hub = bed.scheduler.vehicles[&core_id(car)].hub_id.unwrap();
                let field = if car == 1 { "date_ms" } else { "timestamp_ms" };
                let seen: i64 = bed
                    .store
                    .open()
                    .unwrap()
                    .query_row(
                        "SELECT count(*) FROM lifecycle_open_rows
                     WHERE vehicle_id = ?1 AND json_extract(row_json, ?2) = ?3",
                        rusqlite::params![hub.to_string(), format!("$.{field}"), time],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(seen, 1, "lost the original sample time for car {car}");
            }
        })
        .await;
}

#[test]
fn full_volume_retries_are_bounded_and_require_the_same_vehicle() {
    let mut bed = TickBed::owner();
    let make = |car, index| SnapshotItem {
        vehicle: core_vehicle(car, "online"),
        snapshot: VehicleData::for_test(car, parked_fields()),
        received_at_ms: index,
    };
    let mut batch = TickBatch::default();
    for car in [1, 2, 3] {
        for i in 0..10 {
            batch.admit_snapshot(make(car, i), bed.now());
        }
    }
    bed.scheduler.hold_failed_polls(batch, PollCapacity::FULL);
    assert_eq!(bed.scheduler.held_polls.len(), 16);

    let mut fresh = TickBatch::default();
    let mut different = make(1, 10);
    different.vehicle.vin = "replacement".into();
    fresh.admit_snapshot(different, bed.now());
    bed.scheduler.prepend_held_polls(&mut fresh);
    assert_eq!(fresh.snapshots.len(), 1);
    assert_eq!(bed.scheduler.held_polls.len(), 8);

    let mut fresh = TickBatch::default();
    fresh.admit_snapshot(make(2, 10), bed.now());
    bed.scheduler.prepend_held_polls(&mut fresh);
    assert!(bed.scheduler.held_polls.is_empty());
    assert_eq!(fresh.snapshots.len(), 9);
    assert!(fresh.snapshots.iter().all(|p| p.vehicle.id == core_id(2)));
    for (n, a) in fresh.snapshot_admissions.iter().enumerate() {
        assert_eq!(a.index, n);
        assert!(!a.inserted.load(Ordering::Relaxed));
    }
    assert_eq!(fresh.snapshots.last().unwrap().received_at_ms, 10);

    let mut failed = TickBatch::default();
    failed.admit_snapshot(make(1, 11), bed.now());
    bed.scheduler.hold_failed_polls(failed, PollCapacity::FULL);
    let mut listed = TickBatch::default();
    let mut replacement = core_vehicle(1, "asleep");
    replacement.vin = "replacement".into();
    listed.discoveries.push(DiscoveryItem {
        vehicle: replacement,
        received_at_ms: 12,
    });
    bed.scheduler.prepend_held_polls(&mut listed);
    assert!(listed.snapshots.is_empty());
    assert!(bed.scheduler.held_polls.is_empty());
}

#[tokio::test]
async fn full_volume_does_not_hold_window_polls_or_other_write_failures() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            for continuous in [false, true] {
                let mut bed = TickBed::owner();
                bed.scheduler.continuous_recording = continuous;
                bed.list(vec![core_vehicle(1, "online")]).await;
                seam.tick_volume_full.store(!continuous, Ordering::SeqCst);
                seam.set_tick_commit_fault(continuous);
                assert!(matches!(bed.read_due().await.1, TickOutcome::Failed));
                assert!(bed.scheduler.held_polls.is_empty());
                seam.tick_volume_full.store(false, Ordering::SeqCst);
                seam.set_tick_commit_fault(false);
            }
        })
        .await;
}

#[tokio::test]
async fn empty_ticks_cannot_extend_a_storage_outage_or_lose_the_pending_gap() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.scheduler.continuous_recording = true;
            bed.list(vec![core_vehicle(1, "online")]).await;
            let now = bed.wall();
            bed.scheduler.pending.gaps.push(GapRecord {
                kind: GapKind::HostSuspended,
                vehicle: None,
                started_ms: now - 50,
                ended_ms: Some(now),
                alert: true,
            });
            seam.tick_volume_full.store(true, Ordering::SeqCst);
            assert!(matches!(bed.read_due().await, (1, TickOutcome::Failed)));
            let first = bed.scheduler.account.wait.expect("storage wait");
            assert_eq!(first.1, WaitReason::Store);
            let attempts = seam.tick_commit_attempts.load(Ordering::SeqCst);
            // The event loop can run repeatedly while draining streams
            // or updating settings before the next write is due.
            for _ in 0..8 {
                bed.advance(Duration::from_millis(125));
                assert!(matches!(bed.read_due().await, (0, TickOutcome::Idle)));
            }
            assert_eq!(seam.tick_commit_attempts.load(Ordering::SeqCst), attempts);
            assert_eq!(bed.scheduler.account.wait, Some(first));
            assert_eq!(bed.scheduler.account.store_failures, 1);
            assert_eq!(bed.scheduler.held_polls.len(), 1);
            seam.tick_volume_full.store(false, Ordering::SeqCst);
            // A longer account wait must not postpone local recovery.
            bed.scheduler.account.wait =
                Some((bed.now() + Duration::from_secs(150), WaitReason::Store));
            bed.advance(Duration::from_secs(4));
            assert!(matches!(
                bed.read_due().await,
                (0, TickOutcome::Committed { wrote: true, .. })
            ));
            assert_eq!(bed.scheduler.account.store_failures, 0);
            assert_eq!(bed.scheduler.held_polls.len(), 1);
            let (reads, outcome) = bed.read_due().await;
            assert_eq!(reads, 1);
            assert!(matches!(
                outcome,
                TickOutcome::Committed { wrote: true, .. }
            ));
            assert!(bed.scheduler.held_polls.is_empty());
            assert_eq!(bed.scheduler.account.store_failures, 0);
            assert_eq!(bed.store.collection_gaps(8).unwrap().len(), 2);
        })
        .await;
}
