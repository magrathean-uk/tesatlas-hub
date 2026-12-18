// SPDX-License-Identifier: AGPL-3.0-only

#[tokio::test]
async fn recorded_cars_without_a_database_import_offer_a_physical_bootstrap() {
    use crate::import::source_db::importer::{HandbackRunFile, publish_physical_handback};
    use crate::runtime::operator::authority::HandbackGateClock;
    let mut bed = TickBed::owner();
    bed.scheduler.continuous_recording = true;
    bed.advance(Duration::from_millis(286));
    let ids = [1_234_500_000_000_001, 1_234_500_000_000_002];
    bed.list(ids.map(|id| core_vehicle(id, "online")).to_vec())
        .await;
    assert_eq!(bed.read_due().await.0, 2);
    let cars = ids.map(|id| bed.scheduler.vehicles[&core_id(id)].hub_id.unwrap());
    assert_ne!(cars[0], cars[1]);
    for (index, vehicle) in cars.iter().enumerate() {
        assert_eq!(
            bed.store
                .v2_projection_binding(*vehicle)
                .unwrap()
                .selected_car_id,
            ids[index] as i64
        );
        assert!(bed.store.vehicle_has_v2_base(*vehicle).unwrap());
    }
    let lock = HandbackRunFile::open(bed._dir.path()).unwrap();
    let run = lock.try_acquire().unwrap().unwrap();
    let stop = Arc::default();
    let clock = HandbackGateClock::new(&stop);
    assert!(!crate::db::v2_lineage_rebase_due(
        bed._dir.path(),
        bed.wall()
    ));
    assert!(crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        true
    ));
    assert!(!crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        false
    ));
    let mut mapping = Vec::new();
    let mut receipts = Vec::new();
    for pass in 0..2 {
        let outcomes =
            publish_physical_handback(&bed.store, &bed.cursor_key, &run, &clock).unwrap();
        for (index, vehicle) in cars.iter().enumerate() {
            let head = bed
                .store
                .pending_physical_v3_control_admission_for_vehicle(*vehicle)
                .unwrap()
                .unwrap_or_else(|| {
                    panic!("missing signed physical bootstrap, publication returned {outcomes:?}")
                });
            assert_eq!(head.vehicle_id, *vehicle);
            assert!(crate::db::physical_v3_admission_is_public(&head));
            assert!(!head.manifest.chunks.is_empty());
            assert_eq!(
                bed.store
                    .v2_projection_binding(*vehicle)
                    .unwrap()
                    .selected_car_id,
                ids[index] as i64
            );
            if pass == 0 {
                assert!((1..=i64::from(i16::MAX)).contains(&head.selected_car_id));
                mapping.push(head.selected_car_id);
                receipts.push(head.receipt_id);
            } else {
                assert_eq!(mapping[index], head.selected_car_id);
                assert_eq!(receipts[index], head.receipt_id);
            }
        }
    }
    assert_ne!(receipts[0], receipts[1]);
    assert_ne!(mapping[0], mapping[1]);
    assert!(!crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        true
    ));
    // A state change must advance only its own lineage. The previous
    // signed receipt remains usable after reopening the store.
    bed.advance(Duration::from_secs(300));
    bed.list(vec![
        core_vehicle(ids[0], "asleep"),
        core_vehicle(ids[1], "online"),
    ])
    .await;
    let observed = bed.store.materialised_history(cars[0]).unwrap();
    assert!(
        observed.states.iter().any(|s| s.state == "asleep"),
        "{:?}",
        observed.states
    );
    let reopened = HubStore::open_existing(bed._dir.path()).unwrap();
    // No drive or charge closed. A new state still needs to reach the
    // physical reader without a second journey, wake or service restart.
    assert!(!crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        false
    ));
    assert!(
        crate::db::lineage_publication_due(bed._dir.path(), bed.wall(), true),
        "unpublished recorder sleep is invisible to the supervisor"
    );
    let changed = publish_physical_handback(&reopened, &bed.cursor_key, &run, &clock).unwrap();
    let updated = reopened
        .pending_physical_v3_control_admission_for_vehicle(cars[0])
        .unwrap()
        .unwrap();
    assert_ne!(updated.receipt_id, receipts[0], "{changed:?}");
    assert_eq!(updated.selected_car_id, mapping[0]);
    assert_eq!(updated.head_sequence, 2);
    assert!(!crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        true
    ));
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let prior = reopened
        .retained_physical_v3_admission_for_receipt_at(cars[0], &receipts[0], now, true)
        .unwrap()
        .unwrap();
    assert_eq!(prior.admission.selected_car_id, mapping[0]);
    let other = reopened
        .pending_physical_v3_control_admission_for_vehicle(cars[1])
        .unwrap()
        .unwrap();
    assert_eq!(other.receipt_id, receipts[1]);
    assert!(!reopened.has_handback_candidates().unwrap());
}
