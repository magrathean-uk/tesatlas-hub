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
    // It waits, because the publication packs the car's whole history again.
    assert!(!crate::db::lineage_publication_due(
        bed._dir.path(),
        bed.wall(),
        true
    ));
    assert!(
        crate::db::lineage_publication_due(
            bed._dir.path(),
            bed.wall() + 6 * 60 * 60 * 1000,
            true
        ),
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

/// A new Hub offers a car's history at service start, before the first read of the
/// car. The rows of that first read must not withdraw the offer.
#[tokio::test]
async fn a_head_published_before_the_cars_first_row_is_still_served_after_it() {
    use crate::import::source_db::importer::{HandbackRunFile, publish_physical_handback};
    use crate::runtime::operator::authority::HandbackGateClock;
    let mut bed = TickBed::owner();
    bed.scheduler.continuous_recording = true;
    let id = 1_234_500_000_000_004;
    // The setup of a new Hub stores the car without reading it.
    finish_collection(
        &bed.store,
        &bed.cursor_key,
        &ManualCollection {
            vehicles: vec![core_vehicle(id, "online")],
            snapshots: Vec::new(),
            failures: Vec::new(),
        },
    )
    .await
    .unwrap();
    bed.list(vec![core_vehicle(id, "online")]).await;
    let car = bed.scheduler.vehicles[&core_id(id)].hub_id.unwrap();
    assert!(!bed.store.import_seam_present(car).unwrap(), "the car has no row yet");

    let lock = HandbackRunFile::open(bed._dir.path()).unwrap();
    let run = lock.try_acquire().unwrap().unwrap();
    let stop = Arc::default();
    let clock = HandbackGateClock::new(&stop);
    let outcomes = publish_physical_handback(&bed.store, &bed.cursor_key, &run, &clock).unwrap();
    let first = bed
        .store
        .pending_physical_v3_control_admission_for_vehicle(car)
        .unwrap()
        .unwrap_or_else(|| panic!("no physical head, publication returned {outcomes:?}"));

    bed.advance(Duration::from_secs(60));
    let mut fields = parked_fields();
    fields["drive_state"]["latitude"] = json!(51.0);
    fields["drive_state"]["longitude"] = json!(-2.0);
    bed.scheduler.begin_tick();
    let batch = TickBatch {
        snapshots: vec![bed.read_item(id, fields)],
        ..TickBatch::default()
    };
    assert!(matches!(
        bed.commit(batch).await,
        TickOutcome::Committed { wrote: true, .. }
    ));
    assert!(bed.store.import_seam_present(car).unwrap(), "the first read stored a row");

    let served = bed
        .store
        .pending_physical_v3_control_admission_for_vehicle(car)
        .unwrap()
        .expect("the head is still served");
    assert_eq!(served.receipt_id, first.receipt_id);
    let delivery = bed.store.car_delivery(car).unwrap();
    assert!(delivery.fetchable, "{delivery:?}");
}

/// The first message of a charge can lack a value the 1.4 schema requires.
/// That one sample is left out; the charge and its other samples are
/// published for a car that was never imported.
#[tokio::test]
async fn a_recorded_charge_with_an_incomplete_first_sample_reaches_the_physical_head() {
    use crate::import::source_db::importer::{HandbackRunFile, publish_physical_handback};
    use crate::runtime::operator::authority::HandbackGateClock;
    let mut bed = TickBed::owner();
    bed.scheduler.continuous_recording = true;
    let id = 1_234_500_000_000_003;
    bed.list(vec![core_vehicle(id, "online")]).await;
    let car = bed.scheduler.vehicles[&core_id(id)].hub_id.unwrap();
    for (state, energy, power) in [
        ("Charging", 0.5, None),
        ("Charging", 1.0, Some(7)),
        ("Charging", 1.5, Some(7)),
        ("Complete", 2.0, Some(0)),
    ] {
        bed.advance(Duration::from_secs(60));
        let mut fields = parked_fields();
        fields["drive_state"]["latitude"] = json!(51.0);
        fields["drive_state"]["longitude"] = json!(-2.0);
        fields["charge_state"] = json!({
            "charging_state": state,
            "battery_level": 55,
            "battery_range": 180.0,
            "ideal_battery_range": 190.0,
            "charge_energy_added": energy,
        });
        if let Some(power) = power {
            fields["charge_state"]["charger_power"] = json!(power);
        }
        bed.scheduler.begin_tick();
        let batch = TickBatch {
            snapshots: vec![bed.read_item(id, fields)],
            ..TickBatch::default()
        };
        assert!(matches!(
            bed.commit(batch).await,
            TickOutcome::Committed { wrote: true, .. }
        ));
    }
    let history = bed.store.materialised_history(car).unwrap();
    assert_eq!(history.charges.len(), 1);
    assert!(history.charges[0].end_date_ms.is_some());
    let (incomplete, complete): (Vec<_>, Vec<_>) = history
        .charge_samples
        .iter()
        .partition(|sample| sample.charger_power_kw.is_none());
    assert_eq!((incomplete.len(), complete.len()), (1, 3));

    let lock = HandbackRunFile::open(bed._dir.path()).unwrap();
    let run = lock.try_acquire().unwrap().unwrap();
    let stop = Arc::default();
    let clock = HandbackGateClock::new(&stop);
    let outcomes = publish_physical_handback(&bed.store, &bed.cursor_key, &run, &clock).unwrap();
    let head = bed
        .store
        .pending_physical_v3_control_admission_for_vehicle(car)
        .unwrap()
        .unwrap_or_else(|| panic!("no physical head, publication returned {outcomes:?}"));
    let mut charges = std::collections::BTreeSet::new();
    let mut samples = std::collections::BTreeSet::new();
    for (index, chunk) in head.manifest.chunks.iter().enumerate() {
        let pack = bed
            .store
            .packs_dir()
            .join("sha256")
            .join(format!("{}.sqlite.zst", chunk.sha256));
        let bytes = zstd::stream::decode_all(std::fs::File::open(pack).unwrap()).unwrap();
        let inspect = bed._dir.path().join(format!("inspect-{index}.sqlite"));
        std::fs::write(&inspect, bytes).unwrap();
        let connection = rusqlite::Connection::open(inspect).unwrap();
        let ids = |table: &str| -> Vec<i64> {
            connection
                .prepare(&format!("SELECT id FROM {table}"))
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        charges.extend(ids("charging_processes"));
        samples.extend(ids("charges"));
    }
    assert_eq!(charges.into_iter().collect::<Vec<_>>(), [history.charges[0].id]);
    assert_eq!(
        samples,
        complete.iter().map(|sample| sample.id).collect::<std::collections::BTreeSet<_>>(),
        "every sample but the incomplete one"
    );
}
