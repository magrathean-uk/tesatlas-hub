// SPDX-License-Identifier: AGPL-3.0-only

// A session an import stored as the collector's own open one is retired when an
// incremental refresh finds that the source has finished or deleted it, so a
// later switch to recording never closes it a second time over the finished row.
// Each test needs a fresh disposable PostgreSQL fixture
// (`scripts/test-history-postgres.sh`).

/// 2027-01-15, after every row of the fixture source.
const RETIREMENT_START_MS: i64 = 1_800_000_000_000;

/// Drive 1102 ends (the fixture leaves it open) and charge 1202 starts.
const RETIREMENT_OPEN_CHARGE: &str = "
    UPDATE public.drives SET end_date = '2026-12-01 12:10:30', end_position_id = 1303,
        end_km = 120.0, distance = 1.0, duration_min = 1
    WHERE id = 1102 AND end_date IS NULL;
    INSERT INTO public.charging_processes (id, car_id, position_id, start_date)
    VALUES (1202, 101, 1303, '2026-12-01 12:24:00');
    INSERT INTO public.charges
        (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
    VALUES (1403, 1202, '2026-12-01 12:24:00', 47, 0.0, 5, 188.0)";

const RETIREMENT_MORE_SAMPLES: &str = "
    INSERT INTO public.charges
        (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
    VALUES (1404, 1202, '2026-12-01 13:24:00', 55, 4.5, 5, 220.0)";

const RETIREMENT_FINISH_CHARGE: &str = "
    INSERT INTO public.charges
        (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
    VALUES (1404, 1202, '2026-12-01 13:24:00', 55, 4.5, 0, 220.0);
    UPDATE public.charging_processes SET end_date = '2026-12-01 13:24:00',
        charge_energy_added = 4.5, duration_min = 60 WHERE id = 1202";

/// The finishing update also corrects the start, as when the source reuses or
/// repairs a row: the finished row no longer matches the inherited one's start.
const RETIREMENT_CORRECT_CHARGE_START: &str = "
    ; UPDATE public.charging_processes SET start_date = start_date - interval '1 minute' WHERE id = 1202";
const RETIREMENT_CORRECT_DRIVE_START: &str = "
    ; UPDATE public.drives SET start_date = start_date - interval '1 minute' WHERE id = 1102";

/// The fixture with charge 1202 open in the source and inherited by the store.
async fn retirement_charge_fixture(source_key: &str) -> ViewFixture {
    let fixture = view_fixture(source_key).await;
    fixture.change("open a charge", RETIREMENT_OPEN_CHARGE).await;
    retirement_full_import(&fixture).await;
    assert_eq!(retirement_state(&fixture).open_charge.expect("inherited charge").id, 1202);
    fixture
}

async fn retirement_full_import(fixture: &ViewFixture) {
    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )
    .await
    .expect("full import");
}

fn retirement_state(fixture: &ViewFixture) -> crate::lifecycle::OpenSessionState {
    let record = fixture.store.load_lifecycle_state(fixture.vehicle).unwrap().expect("lifecycle state");
    crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode")
}

fn retirement_open_rows(store: &HubStore, vehicle: Uuid, domains: &str) -> Vec<(i64, String)> {
    let connection = store.open().unwrap();
    let mut statement = connection
        .prepare(
            "SELECT source_row_id, row_json FROM lifecycle_open_rows
              WHERE vehicle_id = ?1 AND instr(?2, ',' || domain || ',') > 0
              ORDER BY source_table, source_row_id",
        )
        .unwrap();
    statement
        .query_map(rusqlite::params![vehicle.to_string(), domains], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

const RETIREMENT_DRIVE_ROWS: &str = ",drive,position,";
const RETIREMENT_CHARGE_ROWS: &str = ",charge,charge_sample,";

/// The stored bytes of one finished row.
fn retirement_row(store: &HubStore, vehicle: Uuid, kind: &str, id: i64) -> String {
    store
        .open()
        .unwrap()
        .query_row(
            &format!("SELECT {kind}_json FROM materialised_{kind}s WHERE vehicle_id = ?1 AND {kind}_id = ?2"),
            rusqlite::params![vehicle.to_string(), id],
            |row| row.get(0),
        )
        .expect("finished row")
}

/// Always-on recording starts, then the car reports that it sleeps.
fn retirement_record_and_sleep(store: &HubStore, vehicle: Uuid) {
    crate::db::begin_always_on_era(&store.open().unwrap(), RETIREMENT_START_MS).expect("always-on start");
    let source_id = store.history_refresh_basis(vehicle).unwrap().expect("basis").0.account_id;
    store
        .accept_owner_observation_and_lifecycle(
            &crate::db::ObservationInput {
                source_id,
                vehicle_id: vehicle,
                observed_at_ms: RETIREMENT_START_MS + 60_000,
                payload: serde_json::json!({
                    "record_type": "owner_api_discovery_v1",
                    "source_vehicle_id": "9",
                    "source_vehicle_state": "asleep",
                }),
            },
            RETIREMENT_START_MS + 60_000,
            101,
        )
        .expect("sleep report");
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_of_a_charge_the_source_finished_before_recording_starts() {
    let fixture = retirement_charge_fixture("retire-charge").await;
    fixture
        .change("finish the charge", &format!("{RETIREMENT_FINISH_CHARGE}{RETIREMENT_CORRECT_CHARGE_START}"))
        .await;

    // Interrupted before the commit: the old state stays whole.
    let before = (retirement_state(&fixture), retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_CHARGE_ROWS));
    fixture.store.inject_stream_fault(crate::db::StreamFaultPoint::Commit);
    let failed = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(), 0,
        HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
    )
    .await;
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        (retirement_state(&fixture), retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_CHARGE_ROWS)),
        before
    );

    fixture.incremental("finish the charge").await;
    let state = retirement_state(&fixture);
    assert_eq!(state.open_charge, None, "the finished charge is not open in the Hub");
    assert_eq!(state.imported_open.as_ref().unwrap().charge_source_row_id, None);
    assert!(retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_CHARGE_ROWS).is_empty());

    // A repeated refresh changes nothing.
    fixture.assert_checkpoint_only("repeated").await;
    assert_eq!(retirement_state(&fixture), state);

    let row = retirement_row(&fixture.store, fixture.vehicle, "charge", 1202);
    // A restart between the refresh and the start of recording.
    let reopened = HubStore::initialize(fixture.store.database_path().parent().unwrap()).unwrap();
    retirement_record_and_sleep(&reopened, fixture.vehicle);
    assert_eq!(retirement_row(&reopened, fixture.vehicle, "charge", 1202), row);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_of_a_drive_the_source_finished_before_recording_starts() {
    let fixture = view_fixture("retire-drive").await;
    assert_eq!(retirement_state(&fixture).open_drive.expect("inherited drive").id, 1102);
    fixture
        .change("finish the drive", &format!("{VIEW_APPEND_DRIVE_AND_CHARGE}{RETIREMENT_CORRECT_DRIVE_START}"))
        .await;
    fixture.incremental("finish the drive").await;
    let state = retirement_state(&fixture);
    assert_eq!(state.open_drive, None);
    assert_ne!(state.phase, crate::lifecycle::VehiclePhase::Driving);
    assert!(retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_DRIVE_ROWS).is_empty());

    let row = retirement_row(&fixture.store, fixture.vehicle, "drive", 1102);
    retirement_record_and_sleep(&fixture.store, fixture.vehicle);
    assert_eq!(retirement_row(&fixture.store, fixture.vehicle, "drive", 1102), row);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_leaves_a_still_open_charge_inherited_with_its_newest_samples() {
    let fixture = retirement_charge_fixture("retire-still-open").await;
    fixture.change("more samples", RETIREMENT_MORE_SAMPLES).await;
    fixture.incremental("more samples").await;
    let open = retirement_state(&fixture).open_charge.expect("still inherited");
    assert_eq!((open.id, open.sample_count, open.last_energy_added), (1202, 2, Some(4.5)));
    assert_eq!(
        retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_CHARGE_ROWS)
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        // `charges` sorts before `charging_processes`.
        vec![1403, 1404, 1202]
    );

    retirement_record_and_sleep(&fixture.store, fixture.vehicle);
    assert_eq!(retirement_state(&fixture).open_charge, None);
    let row: serde_json::Value =
        serde_json::from_str(&retirement_row(&fixture.store, fixture.vehicle, "charge", 1202)).unwrap();
    assert_eq!(row["charge_energy_added"], 4.5, "closed once, with the newest sample");
    let charges = view_read_model(&fixture.store, fixture.vehicle);
    assert_eq!(view_ids(&charges, "charges").iter().filter(|id| **id == 1202).count(), 1);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_of_a_drive_the_source_deleted() {
    let fixture = view_fixture("retire-deleted").await;
    fixture
        .change(
            "delete the open drive",
            "UPDATE public.drives SET start_position_id = NULL WHERE id = 1102;
             DELETE FROM public.positions WHERE drive_id = 1102;
             DELETE FROM public.drives WHERE id = 1102",
        )
        .await;
    fixture.incremental("delete the open drive").await;
    assert_eq!(retirement_state(&fixture).open_drive, None);
    assert!(retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_DRIVE_ROWS).is_empty());
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_on_a_repeated_full_import() {
    let fixture = retirement_charge_fixture("retire-full-import").await;
    fixture.change("finish the charge", RETIREMENT_FINISH_CHARGE).await;
    retirement_full_import(&fixture).await;
    assert_eq!(retirement_state(&fixture).open_charge, None);
    assert!(retirement_open_rows(&fixture.store, fixture.vehicle, RETIREMENT_CHARGE_ROWS).is_empty());
}

/// A Hub upgraded while its state already holds a finished session: an earlier
/// build's refresh left the state as the import wrote it.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn retirement_at_the_first_always_on_start_of_an_upgraded_store() {
    let fixture = retirement_charge_fixture("retire-upgraded").await;
    let stale = fixture.store.load_lifecycle_state(fixture.vehicle).unwrap().unwrap();
    let rows = fixture.store.load_imported_open_session(
        fixture.store.history_refresh_basis(fixture.vehicle).unwrap().unwrap().0.account_id,
        fixture.vehicle,
    )
    .unwrap()
    .unwrap();
    fixture.change("finish the charge", RETIREMENT_FINISH_CHARGE).await;
    fixture.incremental("finish the charge").await;
    // Put the state and its rows back as the earlier build left them.
    let source_id = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().unwrap().0.account_id;
    let connection = fixture.store.open().unwrap();
    connection
        .execute(
            "UPDATE vehicle_lifecycle_state SET open_session_json = ?2 WHERE vehicle_id = ?1",
            rusqlite::params![fixture.vehicle.to_string(), stale.open_session_json],
        )
        .unwrap();
    let charge = rows.charge.expect("charge");
    for (table, id, domain, parent, json) in std::iter::once((
        "charging_processes", charge.id, "charge", None, serde_json::to_string(&charge).unwrap(),
    ))
    .chain(rows.charge_samples.iter().map(|sample| {
        ("charges", sample.id, "charge_sample", Some(charge.id), serde_json::to_string(sample).unwrap())
    })) {
        connection
            .execute(
                "INSERT OR REPLACE INTO lifecycle_open_rows(
                    source_id, source_table, source_row_id, vehicle_id, car_id, domain, parent_source_row_id, row_json
                 ) VALUES (?1, ?2, ?3, ?4, 101, ?5, ?6, ?7)",
                rusqlite::params![source_id.to_string(), table, id, fixture.vehicle.to_string(), domain, parent, json],
            )
            .unwrap();
    }
    drop(connection);

    let row = retirement_row(&fixture.store, fixture.vehicle, "charge", 1202);
    retirement_record_and_sleep(&fixture.store, fixture.vehicle);
    assert_eq!(retirement_row(&fixture.store, fixture.vehicle, "charge", 1202), row);
    assert_eq!(retirement_state(&fixture).open_charge, None);
}
