// SPDX-License-Identifier: AGPL-3.0-only

// A failed turn of the collector-less publication drain is noted for `status`.
// Synthetic data only.

#[tokio::test]
async fn drain_without_collector_notes_a_failed_turn() {
    let temp = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temp.path()).expect("store");
    let key = CursorKey::from_bytes([39; 32]);
    let vehicle = v2_base_with_pending_work(&store, &key, 9, DRAIN_VIN, None, DRAIN_AT);
    add_pending_observation(&store, 9, DRAIN_VIN, DRAIN_AT + 60_000, "P", 0);
    assert!(store.car_delivery(vehicle).expect("delivery").fetchable);

    store.instrumentation().fail_publication_turns(1);
    let (_stop, mut stopped) = watch::channel(false);
    let pass = drain_pending_publication_pass(&store, &key, None, &mut stopped, &drain_config())
        .await
        .expect("pass");
    assert_eq!(pass.failed, 1);
    let delivery = store.car_delivery(vehicle).expect("delivery");
    assert_eq!(delivery.reason, Some("publication_failed"));
    assert!(delivery.not_since_ms.is_some());
}
