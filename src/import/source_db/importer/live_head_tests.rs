// SPDX-License-Identifier: AGPL-3.0-only

// Review round 2 (the view side of the live path), against the disposable
// two-car PostgreSQL fixture with the sparse scale history: what an incremental
// refresh changed, as opposed to what it only re-read, decides the overlay's
// folds, and a full import leaves no stored route behind the head.

/// A full import of the recorder as it is now: the fold a refresh turn runs,
/// or the supported import of a stopped service.
async fn full_import_now(fixture: &ViewFixture) {
    Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store,
        &fixture.source,
        &fixture.password,
        &fixture.cursor_key,
        &fixture.request,
        view_import_limits(),
        Default::default(),
    ))
    .await
    .expect("full import");
}

fn epoch_ms_now() -> i64 {
    i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap()
}

/// A position of the head's newest drive and a sample of a head charge, with
/// the IDs right below `live_trial_sql(1, ..)`'s first ID: one source
/// checkpoint range (256 IDs) holds them and the append's first rows, as a
/// recorder's ascending IDs put a closed session next to the one before it.
const ADJACENT_HEAD_ROWS_SQL: &str = "
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
        SELECT 300009998, 101, id, start_date + interval '1185 seconds', -38.0, -15.0, start_km + 11.9
          FROM public.drives WHERE id = 1011040;
    INSERT INTO public.charges
        (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
        VALUES (300009999, 1201, '2026-12-01 11:00:00', 48, 3.0, 6, 190.0)";

/// A closed head drive whose positions fill a checkpoint range of their own.
const OWN_RANGE_HEAD_DRIVE_SQL: &str = "
    INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES (2000000, 101, '2026-11-20 09:00:00', 500.0);
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
        SELECT 200000000 + g, 101, 2000000, timestamp '2026-11-20 09:00:00' + g * interval '10 seconds',
               -38.1 + g * 0.00001, -15.1, 500.0 + g * 0.01
          FROM generate_series(0, 99) AS g;
    UPDATE public.drives SET end_date = '2026-11-20 09:16:30', start_position_id = 200000000,
           end_position_id = 200000099, end_km = 501.0, distance = 1.0, duration_min = 17
     WHERE id = 2000000";

/// A fresh head includes the standalone endpoint, although the open charge
/// that shares it is withheld. An update must reach the same result by a
/// fold when the drive-scoped live read cannot supply that endpoint.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn stationary_drive_endpoint_shared_with_open_charge_matches_fresh_head_after_fold() {
    use crate::runtime::{
        history_rebuild::FoldCause,
        live_overlay::{CatchUp, LiveOverlay, RecorderRoutes},
    };
    let fixture = Box::pin(view_fixture("live-shared-endpoint")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let (drive, process, endpoint) = (3_000_001_i64, 3_100_001_i64, 300_015_000_i64);
    fixture.change("closed drive and open charge", &format!(
        "{};
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
             VALUES ({endpoint}, 101, NULL, '2026-12-02 11:01:00', -38.25, -15.25, 230.0);
         UPDATE public.drives SET end_position_id = {endpoint} WHERE id = {drive};
         UPDATE public.charging_processes SET position_id = {endpoint}, end_date = NULL WHERE id = {process}",
        live_trial_sql(1, 3)
    )).await;

    let fresh = Box::pin(fresh_publication_rows(&fixture)).await;
    let drive_key = ("drives".to_owned(), drive);
    let endpoint_key = ("positions".to_owned(), endpoint);
    assert!(fresh.contains_key(&drive_key) && fresh.contains_key(&endpoint_key), "bootstrap keeps the drive and its endpoint");
    assert!(!fresh.contains_key(&("charging_processes".to_owned(), process)), "bootstrap withholds the open charge");

    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "the incomplete live root folds");
    assert!(!overlay.live_rows(fixture.vehicle).iter().any(|row| row.table == "drives" && row.id == drive));
    drop(overlay);
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("restart overlay");
    let repeated = overlay.catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now()).await.expect("retry");
    assert_eq!(repeated, CatchUp::Fold(FoldCause::UnpublishableChange), "restart and retry retain the fold");

    Box::pin(full_import_now(&fixture)).await;
    let admission = fixture.store.pending_physical_v3_control_admission_for_vehicle(fixture.vehicle).unwrap().unwrap();
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    for (table, id, key) in [("drives", drive, drive_key), ("positions", endpoint, endpoint_key)] {
        let rows = crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fixture.store.packs_dir(), table).unwrap();
        assert_eq!(rows.iter().find(|row| row.id == id).map(|row| row.digest()), fresh.get(&key).copied(), "{table} matches fresh capture");
        if table == "drives" {
            assert_eq!(rows.iter().find(|row| row.id == id).and_then(|row| row.int("end_position_id")), Some(endpoint));
        } else {
            assert_eq!(rows.iter().find(|row| row.id == id).and_then(|row| row.int("drive_id")), None);
        }
    }
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence: 0 }), "the folded head serves: {carried:?}");
}

/// Review H-4: an append whose first rows share a source checkpoint range
/// with a head drive's last position and a head charge's last sample. The
/// refresh re-reads those head sessions and writes them unchanged; the
/// overlay publishes the append as a step (it used to fold the whole history
/// first) and holds only the new drive and charge.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_append_sharing_a_checkpoint_range_with_head_sessions_is_published_live_not_folded() {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes};
    let fixture = Box::pin(view_fixture("live-adjacent")).await;
    fixture.change("adjacent head rows", ADJACENT_HEAD_ROWS_SQL).await;
    Box::pin(full_import_now(&fixture)).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;

    fixture.change("append", &live_trial_sql(1, 500)).await;
    let Some((report, Some(stats))) = Box::pin(fixture.scoped_first(HistoryRefreshScope::Tail)).await else {
        panic!("the tail path takes the append");
    };
    assert!(!report.skipped);
    assert!(
        stats.affected_drives >= 2 && stats.affected_charging_processes >= 2,
        "the head sessions sharing the range are re-read with the append: {stats:?}"
    );
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now())
        .await
        .expect("catch-up");
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "the append is published live: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1 && app_live >= 1, "the waiting App gets the append");
    let rows = overlay.live_rows(fixture.vehicle);
    let live = |table: &str| rows.iter().filter(|row| row.table == table).map(|row| row.id).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(live("drives"), std::collections::BTreeSet::from([3_000_001]), "only the new drive is live");
    assert_eq!(live("charging_processes"), std::collections::BTreeSet::from([3_100_001]), "only the new charge is live");
    Box::pin(fixture.assert_equals_fresh_import("after the adjacent append")).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence } if live_sequence == app_live), "{carried:?}");
}

/// Review H-5: a head drive deleted in the recorder, its rows alone in their
/// checkpoint range and no other session changed. The refresh removes it
/// from the read model; the overlay asks for a fold (it used to go on
/// publishing steps against a head that still shows the drive) and serves the
/// published head until the fold publishes the new one.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_head_drive_deleted_in_the_recorder_folds_the_overlay() {
    use crate::runtime::{
        history_rebuild::FoldCause,
        live_overlay::{BaseQuery, CatchUp, LiveAnswer, LiveOverlay, RecorderRoutes},
    };
    let fixture = Box::pin(view_fixture("live-head-delete")).await;
    fixture.change("a head drive in its own range", OWN_RANGE_HEAD_DRIVE_SQL).await;
    Box::pin(full_import_now(&fixture)).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let deleted = 2_000_000_i64;
    assert!(view_ids(&view_read_model(&fixture.store, fixture.vehicle), "drives").contains(&deleted));

    fixture
        .change(
            "delete a head drive",
            &format!(
                "UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = {deleted};
                 DELETE FROM public.positions WHERE drive_id = {deleted};
                 DELETE FROM public.drives WHERE id = {deleted}"
            ),
        )
        .await;
    let Some((report, Some(stats))) = Box::pin(fixture.scoped_first(HistoryRefreshScope::Full)).await else {
        panic!("the incremental path takes the delete");
    };
    assert!(!report.skipped);
    assert_eq!(stats.writes.drives_removed, 1, "{stats:?}");
    let model = Box::pin(fixture.assert_equals_fresh_import("after the head delete")).await;
    assert!(!view_ids(&model, "drives").contains(&deleted));
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now())
        .await
        .expect("catch-up");
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "a deleted head drive folds");
    let answer = overlay
        .resolve(&BaseQuery {
            vehicle_id: fixture.vehicle,
            base_receipt_id: &head.receipt_id,
            base_manifest_id: &head.manifest_id,
            base_manifest_sha256: &head.manifest_sha256,
            base_sequence: head.sequence,
            base_live_sequence: 0,
            current: &head,
        })
        .expect("resolve");
    // The fold is a rebuild: until it publishes, the App is served the
    // published head, as a 1.4 reader is.
    assert_eq!(answer, LiveAnswer::NoOp { live_sequence: 0 }, "the published head stays served until the fold");

    // The fold publishes a head without the drive and the overlay serves again.
    Box::pin(full_import_now(&fixture)).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{carried:?}");
}

/// Review round 2, new high: an older closed head drive whose route the
/// backfill has not stored yet. The recorder edits the latitude of one of its
/// interior positions (the drive row and its endpoints unchanged) and the full
/// comparison takes the incremental path. With no stored route to compare,
/// the first route used to count as cache population: the edit went unnoticed
/// and live clients kept the old route. The source checkpoint now says the
/// drive's own rows changed, so the overlay folds and the new head carries the
/// edited route.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_interior_position_edit_of_a_head_drive_with_no_stored_route_folds() {
    use crate::runtime::{
        history_rebuild::FoldCause,
        live_overlay::{CatchUp, LiveOverlay, RecorderRoutes},
    };
    let fixture = Box::pin(view_fixture("live-unrouted-edit")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let (drive, position) = (1_010_500_i64, 1_010_500_i64 * 120 + 60);
    let route_stored = || -> bool {
        fixture
            .store
            .open()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM drive_route_positions WHERE vehicle_id = ?1 AND drive_id = ?2)",
                rusqlite::params![fixture.vehicle.to_string(), drive],
                |row| row.get(0),
            )
            .unwrap()
    };
    assert!(!route_stored(), "the backfill has not reached the drive");

    fixture.change("edit an interior position", &format!("UPDATE public.positions SET latitude = -37.5 WHERE id = {position}")).await;
    let Some((report, Some(stats))) = Box::pin(fixture.scoped_first(HistoryRefreshScope::Full)).await else {
        panic!("the incremental path takes the edit");
    };
    assert!(!report.skipped);
    assert!(stats.affected_drives >= 1, "{stats:?}");
    assert!(route_stored(), "the refresh stored the drive's first route");
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now())
        .await
        .expect("catch-up");
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "the edited head route is a change");
}

/// Review round 3: the same edit, with the route backfill running between the
/// edit and the next checkpoint comparison. The backfill reads the drive's
/// route on a snapshot of its own and stores the edited bytes without moving
/// the checkpoint, so the stored route already equals what the refresh reads
/// again. The checkpoint still names the drive, and that alone makes it a
/// change: the overlay folds, and the new head carries the edited position.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_interior_position_edit_of_a_head_drive_masked_by_the_route_backfill_folds() {
    use crate::runtime::{
        history_rebuild::FoldCause,
        live_overlay::{CatchUp, LiveOverlay, RecorderRoutes},
    };
    let fixture = Box::pin(view_fixture("live-backfilled-edit")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let (drive, position) = (1_010_500_i64, 1_010_500_i64 * 120 + 60);
    let edited = |rows: &[crate::db::PublicPositionRow]| {
        rows.iter().find(|row| row.position.id == position).map(|row| (row.position.latitude - -37.5).abs() < 1e-9)
    };
    fixture.assert_route_pending(drive);

    fixture.change("edit an interior position", &format!("UPDATE public.positions SET latitude = -37.5 WHERE id = {position}")).await;
    // The backfill stores the edited route; the checkpoint has not moved.
    Box::pin(fixture.backfill_all()).await;
    assert_eq!(edited(&fixture.served_route(drive)), Some(true), "the stored route already holds the edit");
    let Some((report, Some(stats))) = Box::pin(fixture.scoped_first(HistoryRefreshScope::Full)).await else {
        panic!("the incremental path takes the edit");
    };
    assert!(!report.skipped);
    assert!(stats.affected_drives >= 1, "{stats:?}");
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now())
        .await
        .expect("catch-up");
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "the masked head route edit is a change");

    // The fold publishes a head with the edited position and the overlay
    // serves it.
    Box::pin(full_import_now(&fixture)).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{carried:?}");
    let admission = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("head");
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    let latitude = crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fixture.store.packs_dir(), "positions")
        .expect("head rows")
        .into_iter()
        .find(|row| row.id == position)
        .and_then(|row| row.int("latitude_e6"));
    assert_eq!(latitude, Some(-37_500_000), "the new head carries the edited position");
}

/// Review H-7: a drive's route is in the side table; with the service
/// stopped, the recorder edits one of its positions and the supported full
/// import runs. The import drops the routes of the drives it changed (and
/// only those), so the positions route never serves the old position; the
/// backfill reads it again.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_full_import_drops_the_stored_route_of_a_drive_whose_positions_it_changed() {
    let fixture = Box::pin(view_fixture("route-full-import")).await;
    Box::pin(fixture.backfill_all()).await;
    let (drive, position) = (1_010_500_i64, 1_010_500_i64 * 120 + 60);
    let (routes_before, _) = fixture.store.drive_route_totals(fixture.vehicle).expect("route totals");
    let edited = |rows: &[crate::db::PublicPositionRow]| {
        rows.iter().find(|row| row.position.id == position).map(|row| (row.position.latitude - -37.5).abs() < 1e-9)
    };
    assert_eq!(edited(&fixture.served_route(drive)), Some(false));

    fixture.change("edit a position", &format!("UPDATE public.positions SET latitude = -37.5 WHERE id = {position}")).await;
    Box::pin(full_import_now(&fixture)).await;
    fixture.assert_route_pending(drive);
    let (routes_after, _) = fixture.store.drive_route_totals(fixture.vehicle).expect("route totals");
    assert!(
        routes_after < routes_before && routes_before - routes_after <= 3,
        "only the routes of the changed range go: {routes_before} -> {routes_after}"
    );
    Box::pin(fixture.backfill_all()).await;
    assert_eq!(edited(&fixture.served_route(drive)), Some(true), "the backfill serves the recorder's position");
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).expect("route totals").0, routes_before);
}
