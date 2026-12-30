// SPDX-License-Identifier: AGPL-3.0-only

// An import while the car charges or drives, against the disposable two-car
// PostgreSQL fixture with the sparse scale history. The head leaves the open
// session out, so its close reaches a waiting App as a live root and never
// folds the whole history; a session the recorder left open for weeks is
// published as it stands and holds nothing back; an edit of a closed session
// the head holds still folds.

/// An open charge 3_100_001 at a stationary position, with its first two
/// samples: the recorder is charging when the import reads it.
const OPEN_CHARGE_SQL: &str = "
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
        VALUES (300100000, 101, NULL, '2026-12-02 11:00:00', -38.0, -15.0, 230.0);
    INSERT INTO public.charging_processes (id, car_id, position_id, start_date, start_battery_level)
        VALUES (3100001, 101, 300100000, '2026-12-02 11:00:00', 40);
    INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
        VALUES (300100000, 3100001, '2026-12-02 11:00:00', 40, 0.0, 11, 150.0),
               (300100001, 3100001, '2026-12-02 11:30:00', 50, 5.0, 11, 200.0)";

/// The charge ends: one more sample and the closed process row.
const CLOSE_CHARGE_SQL: &str = "
    INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
        VALUES (300100002, 3100001, '2026-12-02 12:00:00', 60, 9.0, 0, 250.0);
    UPDATE public.charging_processes SET end_date = '2026-12-02 12:00:00', end_battery_level = 60,
           charge_energy_added = 9.0, duration_min = 60
     WHERE id = 3100001";

/// An open drive 3_000_001 with its first 30 positions, started at `start`.
fn open_drive_sql(start: &str) -> String {
    format!(
        "INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES (3000001, 101, '{start}', 200.0);
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
            SELECT 300000000 + g, 101, 3000001, timestamp '{start}' + g * interval '10 seconds',
                   -38.0 + g * 0.00001, -15.0, 200.0 + g * 0.01
              FROM generate_series(0, 29) AS g;
         UPDATE public.drives SET start_position_id = 300000000 WHERE id = 3000001"
    )
}

/// The drive ends: 30 more positions and the closed drive row.
const CLOSE_DRIVE_SQL: &str = "
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
        SELECT 300000000 + g, 101, 3000001, timestamp '2026-12-02 10:00:00' + g * interval '10 seconds',
               -38.0 + g * 0.00001, -15.0, 200.0 + g * 0.01
          FROM generate_series(30, 59) AS g;
    UPDATE public.drives SET end_date = '2026-12-02 10:09:50', end_position_id = 300000059,
           end_km = 200.59, distance = 0.59, duration_min = 10
     WHERE id = 3000001";

/// The highest source ID of `table` the served head holds.
fn served_head_max(fixture: &ViewFixture, table: &'static str) -> i64 {
    let admission = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("a published head");
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    let seed = crate::sync::physical_live::HeadSeed::from_head_packs(&admission.manifest, &binding, fixture.store.packs_dir())
        .expect("head seed");
    seed.max_ids.get(table).copied().unwrap_or(0)
}

fn live_ids_of(overlay: &crate::runtime::live_overlay::LiveOverlay, vehicle: Uuid, table: &str) -> std::collections::BTreeSet<i64> {
    overlay.live_rows(vehicle).iter().filter(|row| row.table == table).map(|row| row.id).collect()
}

/// The overlay bound to the head a full import of the recorder as it is now
/// published.
async fn overlay_on_fresh_head(
    fixture: &ViewFixture,
) -> (
    tempfile::TempDir,
    crate::runtime::live_overlay::LiveOverlay,
    crate::runtime::live_overlay::RecorderRoutes,
    crate::sync::physical_live::LiveHeadIdentity,
) {
    use crate::runtime::live_overlay::{LiveOverlay, RecorderRoutes};
    Box::pin(full_import_now(fixture)).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(fixture, &overlay, &routes)).await;
    (overlay_dir, overlay, routes, head)
}

/// The 13 December incident: an import during a charge, then the charge
/// ends. The head never held the open charge, so its close is a live root.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_charge_open_at_import_reaches_the_app_as_a_live_root_when_it_closes() {
    use crate::runtime::live_overlay::CatchUp;
    let fixture = Box::pin(view_fixture("open-charge")).await;
    fixture.change("an open charge", OPEN_CHARGE_SQL).await;
    let (_dir, overlay, routes, head) = Box::pin(overlay_on_fresh_head(&fixture)).await;
    assert_eq!(served_head_max(&fixture, "charging_processes"), 1201, "the head leaves the open charge out");

    // The recorder keeps writing the open charge: nothing to publish yet.
    fixture
        .change(
            "a sample of the open charge",
            "INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
                 VALUES (300100003, 3100001, '2026-12-02 11:45:00', 55, 7.0, 11, 225.0)",
        )
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { .. }), "a growing open charge never folds: {carried:?}");

    fixture.change("the charge ends", CLOSE_CHARGE_SQL).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "the closed charge is a live step: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1 && app_live >= 1, "the waiting App gets the charge");
    assert_eq!(live_ids_of(&overlay, fixture.vehicle, "charging_processes"), std::collections::BTreeSet::from([3_100_001]));
    let samples = overlay
        .live_rows(fixture.vehicle)
        .iter()
        .filter(|row| row.table == "charges" && row.int("charging_process_id") == Some(3_100_001))
        .count();
    assert_eq!(samples, 4, "every sample of the charge reaches the App with it");
    Box::pin(fixture.assert_equals_fresh_import("after the charge closed")).await;
}

/// The same for a drive open at import time.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_drive_open_at_import_reaches_the_app_as_a_live_root_when_it_closes() {
    use crate::runtime::live_overlay::CatchUp;
    let fixture = Box::pin(view_fixture("open-drive")).await;
    fixture.change("an open drive", &open_drive_sql("2026-12-02 10:00:00")).await;
    let (_dir, overlay, routes, head) = Box::pin(overlay_on_fresh_head(&fixture)).await;
    assert!(served_head_max(&fixture, "drives") < 3_000_001, "the head leaves the open drive out");

    fixture.change("the drive ends", CLOSE_DRIVE_SQL).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "the closed drive is a live step: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1 && app_live >= 1, "the waiting App gets the drive");
    assert_eq!(live_ids_of(&overlay, fixture.vehicle, "drives"), std::collections::BTreeSet::from([3_000_001]));
    let route = live_children(&overlay.live_rows(fixture.vehicle), "positions", "drive_id", 3_000_001);
    assert_eq!(route.len(), 60, "every position of the drive reaches the App with it");
    Box::pin(fixture.assert_equals_fresh_import("after the drive closed")).await;
}

/// A drive the recorder left open more than a week before the newest row it
/// holds (a state eight days later): the head publishes it as it stands, and
/// the history after it reaches the App live, with no fold.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_drive_left_open_for_weeks_neither_blocks_the_head_nor_folds() {
    use crate::runtime::live_overlay::CatchUp;
    let fixture = Box::pin(view_fixture("stale-open-drive")).await;
    fixture.change("a drive never closed", &open_drive_sql("2026-12-02 10:00:00")).await;
    fixture
        .change(
            "the recorder records on, eight days later",
            "INSERT INTO public.states (id, car_id, state, start_date) VALUES (9001, 101, 'online', '2026-12-10 10:00:01')",
        )
        .await;
    let (_dir, overlay, routes, head) = Box::pin(overlay_on_fresh_head(&fixture)).await;
    assert_eq!(served_head_max(&fixture, "drives"), 3_000_001, "the head publishes the stale drive as it stands");

    fixture.change("later history", &live_trial_sql(2, 50)).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "later history is live, not a fold: {carried:?}");
    let (app_live, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(app_live >= 1);
    assert_eq!(live_ids_of(&overlay, fixture.vehicle, "drives"), std::collections::BTreeSet::from([3_000_002]));
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, .. }), "the stale drive never folds: {carried:?}");
}

/// Unchanged: an edit of a closed charge the head holds still folds, with an
/// open charge left out of the same head.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_edit_of_a_closed_head_charge_still_folds_beside_a_withheld_open_charge() {
    use crate::runtime::{history_rebuild::FoldCause, live_overlay::CatchUp};
    let fixture = Box::pin(view_fixture("open-charge-head-edit")).await;
    fixture.change("an open charge", OPEN_CHARGE_SQL).await;
    let (_dir, overlay, routes, _head) = Box::pin(overlay_on_fresh_head(&fixture)).await;
    fixture
        .change("edit a closed head charge", "UPDATE public.charging_processes SET charge_energy_added = 6.5 WHERE id = 1201")
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "an edit of a head root folds");
}
