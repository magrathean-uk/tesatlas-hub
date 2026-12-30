// SPDX-License-Identifier: AGPL-3.0-only

// The owner's settings of a car (`control pause`, `control settings`) that are stored
// while the collector works with the copy it read earlier. Every write of the collector
// must leave them as the owner set them. The order of the two is fixed in each test, so
// none of them depends on timing. The data is synthetic.

/// Every setting the owner can change, each different from the default.
fn owner_choice() -> crate::hub_pack::ProjectionCarSettings {
    let default = crate::hub_pack::ProjectionCarSettings::default();
    crate::hub_pack::ProjectionCarSettings {
        enabled: !default.enabled,
        use_streaming_api: !default.use_streaming_api,
        suspend_after_idle_min: default.suspend_after_idle_min + 7,
        suspend_min: default.suspend_min + 9,
        suspend_min_resolved: true,
        req_not_unlocked: !default.req_not_unlocked,
        free_supercharging: !default.free_supercharging,
        lfp_battery: !default.lfp_battery,
    }
}

/// The settings in the store and in the car record that paired clients receive.
fn stored_choices(
    store: &HubStore,
    vehicle_id: Uuid,
) -> [crate::hub_pack::ProjectionCarSettings; 2] {
    let car: String = store
        .open()
        .expect("connection")
        .query_row(
            "SELECT car_json FROM materialised_cars WHERE vehicle_id = ?1",
            [vehicle_id.to_string()],
            |row| row.get(0),
        )
        .expect("the car record");
    let car: crate::hub_pack::ProjectionCar = serde_json::from_str(&car).expect("car");
    [store.load_car_settings(vehicle_id).expect("settings"), car.settings]
}

#[tokio::test]
async fn a_tick_keeps_the_settings_the_owner_stored_after_it_began() {
    // A tick stores a car's settings in three places: with a reply (car 1), for a car it
    // only publishes (car 2), and with a listed change of state (car 3).
    let mut bed = PumpBed::new();
    let now = bed.t0;
    let store = bed.store.clone();
    let reply = |id: u64, received_at_ms: i64| SnapshotItem {
        vehicle: core_vehicle(id, "online"),
        snapshot: VehicleData::for_test(id, parked_fields()),
        received_at_ms,
    };
    let first_ms = current_epoch_millis().expect("clock") - 60_000;
    let mut run = bed.run();
    for id in [1, 2, 3] {
        run.batch
            .admit_discoveries([core_vehicle(id, "online")], first_ms, now);
        run.batch.admit_snapshot(reply(id, first_ms), now);
    }
    assert!(matches!(
        run.commit_now(now).await.expect("the first tick"),
        TickOutcome::Committed { wrote: true, .. }
    ));
    drop(run);
    let cars = [1, 2, 3].map(|id| {
        bed.identities
            .known(&store, CollectorProvider::Legacy, &core_vehicle(id, "online"))
            .expect("identity")
            .expect("a registered car")
            .hub_id
    });

    let mut run = bed.run();
    run.batch.admit_snapshot(reply(1, first_ms + 30_000), now);
    run.batch
        .admit_discoveries([core_vehicle(3, "asleep")], first_ms + 30_000, now);
    // The tick has its answers and its copy of the settings. Now the owner decides.
    for car in cars {
        store
            .replace_car_settings(car, &owner_choice())
            .expect("the owner's settings");
    }
    assert!(matches!(
        run.commit_now(now).await.expect("the second tick"),
        TickOutcome::Committed { wrote: true, .. }
    ));
    drop(run);

    for (car, place) in cars.into_iter().zip(["a reply", "a publication", "a listed state"]) {
        assert_eq!(
            stored_choices(&store, car),
            [owner_choice(), owner_choice()],
            "the write with {place} replaced the owner's settings"
        );
    }
}

#[tokio::test]
async fn setup_keeps_the_settings_the_owner_stored_while_it_waited() {
    for provider in [CollectorProvider::Legacy, CollectorProvider::Fleet] {
        let directory = crate::private_tempdir().expect("temporary store");
        let store = HubStore::initialize(directory.path()).expect("store");
        let key = CursorKey::from_bytes([0x48; 32]);
        // Setup's copy of the car, read before its request went out.
        let mut vehicle = core_vehicle(1, "online");
        vehicle.settings.use_streaming_api = provider == CollectorProvider::Legacy;
        let collection = ManualCollection {
            vehicles: vec![vehicle],
            snapshots: Vec::new(),
            failures: Vec::new(),
        };
        finish_collection_for_provider(&store, &key, &collection, provider)
            .await
            .expect("the first setup");
        let car = store.configured_tesla_vehicles().expect("configured")[0].0;
        let mut chosen = owner_choice();
        chosen.use_streaming_api = true;
        store.replace_car_settings(car, &chosen).expect("the owner's settings");
        finish_collection_for_provider(&store, &key, &collection, provider)
            .await
            .expect("the setup that waited");
        // Fleet has no stream; its setup turns that one setting off.
        chosen.use_streaming_api = provider == CollectorProvider::Legacy;
        assert_eq!(stored_choices(&store, car), [chosen.clone(), chosen], "{provider:?}");
    }
}

#[tokio::test]
async fn a_new_car_record_takes_the_stored_settings() {
    // An older store can hold a car's settings without its record. The first reply
    // creates the record in the lifecycle commit (car 1); a publication seeds it (car 2).
    let mut bed = PumpBed::new();
    let now = bed.t0;
    let store = bed.store.clone();
    let first_ms = current_epoch_millis().expect("clock") - 60_000;
    let mut fields = parked_fields();
    fields["vehicle_config"] = json!({"car_type": "model3"});
    let mut run = bed.run();
    for id in [1, 2] {
        run.batch.admit_snapshot(
            SnapshotItem {
                vehicle: core_vehicle(id, "online"),
                snapshot: VehicleData::for_test(id, fields.clone()),
                received_at_ms: first_ms,
            },
            now,
        );
    }
    run.commit_now(now).await.expect("the first tick");
    drop(run);
    let cars = [1, 2].map(|id| {
        bed.identities
            .known(&store, CollectorProvider::Legacy, &core_vehicle(id, "online"))
            .expect("identity")
            .expect("a registered car")
            .hub_id
    });
    for car in cars {
        store
            .replace_car_settings(car, &owner_choice())
            .expect("the owner's settings");
    }
    let removed = store
        .open()
        .expect("connection")
        .execute("DELETE FROM materialised_cars", [])
        .expect("remove the records");
    assert!(removed >= 2, "{removed}");

    let mut run = bed.run();
    run.batch.admit_snapshot(
        SnapshotItem {
            vehicle: core_vehicle(1, "online"),
            snapshot: VehicleData::for_test(1, fields),
            received_at_ms: first_ms + 30_000,
        },
        now,
    );
    run.commit_now(now).await.expect("the second tick");
    drop(run);
    for car in cars {
        assert_eq!(stored_choices(&store, car), [owner_choice(), owner_choice()]);
    }
}

#[test]
fn an_export_replay_keeps_the_settings_the_owner_stored_after_it_was_planned() {
    // Only the first publication of a car, the one without a base, stores its settings.
    // `rig.vehicle` is the collector's copy; it still has the default settings.
    let rig = ExportRig::without_base();
    rig.store
        .replace_car_settings(rig.vehicle_id, &owner_choice())
        .expect("the owner's settings");
    // An earlier Hub left the suspend length open; the write settles it (C3 R60).
    rig.store
        .open()
        .expect("connection")
        .execute("UPDATE car_settings SET suspend_min_resolved = 0", [])
        .expect("an unresolved row");
    let expected = crate::hub_pack::ProjectionCarSettings {
        suspend_min: crate::hub_pack::ProjectionCarSettings::new_live().suspend_min,
        ..owner_choice()
    };
    let replayed = guard_block_on(replay_export_outbox(
        &rig.store,
        &rig.cursor_key,
        std::slice::from_ref(&rig.vehicle),
        rig.now + 10,
    ))
    .expect("the replay");
    assert_eq!(replayed, 1, "the replay published the car");
    assert_eq!(
        stored_choices(&rig.store, rig.vehicle_id),
        [expected.clone(), expected]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pause_during_a_request_stops_the_reads() {
    // The real loop has read the car's settings and waits for Tesla's list when the owner
    // pauses the car. The pass that is under way may still end; no later one reads the car.
    let mut bed = DrainBed::start_holding(1, |wire, seam| {
        wire.list_hold.store(true, Ordering::SeqCst);
        // Every pass refreshes the settings, so two later passes see two refreshes.
        seam.select_short_settings_refresh();
    })
    .await;
    let requests = Arc::clone(&bed.wire.list_requests);
    bed.wait_for("the held list", || requests.load(Ordering::SeqCst) >= 1).await;
    let (car, _, _) = bed
        .store
        .configured_tesla_vehicles()
        .expect("configured")
        .into_iter()
        .next()
        .expect("a car");
    bed.store
        .edit_car_settings(car, |settings| settings.enabled = false)
        .expect("the pause");
    let seam = Arc::clone(&bed.seam);
    let paused_at = seam.loop_iterations();
    bed.wire.list_hold.store(false, Ordering::SeqCst);
    bed.wait_for("the passes that end the request", || {
        seam.loop_iterations() >= paused_at + 3
    })
    .await;
    let reads = bed.wire.reads.load(Ordering::SeqCst);
    let refreshed = seam.settings_refreshes_completed();
    bed.wait_for("later passes", || {
        seam.loop_iterations() >= paused_at + 5
            && seam.settings_refreshes_completed() >= refreshed + 2
    })
    .await;
    assert!(
        !bed.store.load_car_settings(car).expect("settings").enabled,
        "the collector undid the pause"
    );
    assert_eq!(
        bed.wire.reads.load(Ordering::SeqCst),
        reads,
        "a paused car was read again"
    );
    bed.stop().await.expect("an orderly stop");
}
