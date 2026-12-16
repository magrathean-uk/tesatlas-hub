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
