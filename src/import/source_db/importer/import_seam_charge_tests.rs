// SPDX-License-Identifier: AGPL-3.0-only

//! Charges and charge samples through the import seam (design M03-SEAM-R3,
//! section 4, M03-T17), through the real store and importer path: the plan
//! goes ahead of the packs, publication proves it again, and every head a
//! client can read holds each charge once. Charges follow the extent rule
//! and the recorded links; samples go by instant and are never removed with
//! their charge. Each scenario replays the same source and checks that the
//! replay changes nothing.

use std::collections::BTreeMap;

use rusqlite::params;

use super::*;
use crate::source_db_projection::{SourceDbCharge, SourceDbChargingProcess};
use crate::source_db_stage::{SourceDbStage, SourceDbStageTable};

#[test]
fn handback_nearest_hub_position_preserves_order_and_ties() {
    for positions in [
        vec![],
        vec![(-12, 3)],
        vec![(1, 9), (1, 3), (1, 4)],
        vec![(-3, 9), (3, 2), (3, 1), (-3, 10)],
        vec![(i64::MIN, 8), (i64::MAX, 9), (i64::MIN, 7)],
        (-511_i64..=511)
            .map(|id| ((id / 4) * 3, id + 512))
            .collect(),
    ] {
        let starts = || {
            (i64::MIN..=i64::MIN + 1)
                .chain(-395..=395)
                .chain(i64::MAX - 1..=i64::MAX)
        };
        // Far apart, so that many positions share a gap, then every start.
        for step in [97, 1] {
            let starts = starts().step_by(step).collect::<Vec<_>>();
            let mut nearest = NearestHubPositions::new(starts.iter().copied());
            for &(at, id) in positions.iter().rev() {
                nearest.add(at, id);
            }
            let nearest = nearest.by_start();
            for start in starts {
                let expected = positions
                    .iter()
                    .min_by_key(|(at, id)| (at.abs_diff(start), *at, *id))
                    .map(|(_, id)| *id);
                assert_eq!(nearest.get(&start).copied(), expected, "at {start}");
            }
        }
    }
}

/// A source charging process.
pub(super) fn source_process(id: i64, start_ms: i64, end_ms: i64) -> SourceDbChargingProcess {
    serde_json::from_value(serde_json::json!({
        "id": id, "car_id": CAR, "start_date_ms": start_ms, "end_date_ms": end_ms,
        "charge_energy_added": 5.0, "start_battery_level": 40, "end_battery_level": 60
    }))
    .expect("source charging process")
}

/// A source charge sample.
pub(super) fn source_sample(id: i64, process: i64, date_ms: i64) -> SourceDbCharge {
    serde_json::from_value(serde_json::json!({
        "id": id, "charging_process_id": process, "date_ms": date_ms, "battery_level": 50,
        "charge_energy_added_kwh": 0.25, "charger_power_kw": 11.0, "ideal_range_km": 100.0
    }))
    .expect("source charge sample")
}

fn physical_stage_sample(
    sample: &SourceDbCharge,
    parent: i64,
) -> crate::source_db_projection::SourceDbChargePhysicalV2_2 {
    use crate::hub_pack::ProjectionFixedNumericV2_2::{Finite, NaN};

    let fixed = |value: Option<f64>, scale: i32| {
        value.map_or(NaN, |value| Finite((value * 10_f64.powi(scale)).round() as i64))
    };
    crate::source_db_projection::SourceDbChargePhysicalV2_2 {
        id: i32::try_from(sample.id).expect("physical sample id"),
        charging_process_id: i32::try_from(parent).expect("physical parent id"),
        date_pg_us: sample
            .date_ms
            .saturating_mul(1_000)
            .saturating_sub(946_684_800_000_000),
        battery_heater: sample.battery_heater,
        battery_heater_on: sample.battery_heater_on,
        battery_heater_no_power: sample.battery_heater_no_power,
        battery_level: sample.battery_level.map(|value| value as i16),
        usable_battery_level: sample.usable_battery_level.map(|value| value as i16),
        charge_energy_added_e2: fixed(sample.charge_energy_added_kwh, 2),
        charger_actual_current: sample.charger_actual_current.map(|value| value as i16),
        charger_phases: sample.charger_phases.map(|value| value as i16),
        charger_pilot_current: sample.charger_pilot_current.map(|value| value as i16),
        charger_power: sample.charger_power_kw.unwrap_or_default() as i16,
        charger_voltage: sample.charger_voltage.map(|value| value as i16),
        conn_charge_cable: sample.charge_cable.clone(),
        fast_charger_present: sample.fast_charger_present,
        fast_charger_brand: sample.fast_charger_brand.clone(),
        fast_charger_type: sample.fast_charger_type.clone(),
        ideal_battery_range_km_e2: fixed(sample.ideal_range_km, 2),
        rated_battery_range_km_e2: sample
            .rated_range_km
            .map(|value| Finite((value * 100.0).round() as i64)),
        not_enough_power_to_heat: sample.not_enough_power_to_heat,
        outside_temp_e1: sample
            .outside_temp_c
            .map(|value| Finite((value * 10.0).round() as i64)),
    }
}

/// The base's history with these charges added.
pub(super) fn charge_history(
    processes: Vec<SourceDbChargingProcess>,
    samples: Vec<SourceDbCharge>,
) -> SourceDbHistory {
    let mut history = base_history();
    history.charging_processes = processes;
    history.charges = samples;
    history
}

/// The successor's projection state, every entity recorded.
pub(super) fn capture_all(
    fixture: &Fixture,
    run_id: Uuid,
    projected: &SourceDbProjection,
) -> SourceDbProjectionStateCapture {
    let binding = &fixture.binding;
    let mut capture = direct_projection_state_capture(
        &fixture.store,
        &fixture.gate,
        run_id,
        binding.vehicle_id,
        binding.account_id,
        CAR,
        true,
        state_limits(),
    )
    .expect("capture");
    super::seam_repair_packs::note_source_sessions(&mut capture, projected);
    for car in &projected.snapshot.cars {
        capture.record_car(car).expect("car");
    }
    for drive in &projected.snapshot.drives {
        capture.record_drive(drive).expect("drive");
    }
    for charge in &projected.snapshot.charges {
        capture.record_charge(charge).expect("charge");
    }
    for sample in &projected.snapshot.charge_samples {
        capture.record_charge_sample(CAR, sample).expect("charge sample");
    }
    capture.seal().expect("seal");
    capture
}

/// Plans, writes and publishes one successor of `history`, as the importer
/// does; returns the publication's seam-skipped counts.
pub(super) fn import(fixture: &Fixture, history: &SourceDbHistory, at_ms: i64) -> SourceDbSeamSkipped {
    let projected = project_vehicle(history, CAR).expect("projection");
    let mut planned = plan(fixture, &projected);
    let stage_directory = crate::private_tempdir().expect("stage directory");
    let mut sample_stage = SourceDbStage::create_physical_v3(
        stage_directory.path(),
        crate::physical_fragments::tests::stage_limits(),
    )
    .expect("sample stage");
    for sample in &history.charges {
        let sample = physical_stage_sample(sample, sample.charging_process_id);
        sample_stage
            .insert(SourceDbStageTable::Charges, i64::from(sample.id), &sample)
            .expect("stage source sample");
    }
    sample_stage.seal().expect("seal sample stage");
    let run_id = begin_run(fixture, at_ms);
    let source_fingerprint =
        Sha256Digest::of_bytes(&serde_json::to_vec(history).expect("history fingerprint"));
    let fingerprint = seam_folded_fingerprint(
        &fixture.store, &fixture.gate, fixture.binding.vehicle_id, CAR,
        &projected.snapshot.drives, &projected.snapshot.charges, source_fingerprint,
    );
    if fixture.store.source_fingerprint_matches(fixture.binding.vehicle_id, fingerprint).unwrap() {
        let mut direct = StagedProjectionPacks::new(vec![], projected.report, fingerprint, vec![]);
        promote_unchanged_direct_import(
            &fixture.store, &fixture.gate, run_id, fixture.binding.account_id,
            fixture.binding.vehicle_id, CAR, at_ms, &mut direct,
            Some(crate::db::DirectImportMaterialisation {
                car: &fixture.car,
                drives: &projected.snapshot.drives,
                charges: Some(&projected.snapshot.charges),
                standalone_history: None,
                charge_sample_stage: Some(&sample_stage),
                sample_pack_plan: Some(&planned.seam.packs),
                sample_stage_planned: false,
            }),
            None,
        ).expect("unchanged import promotion");
        return SourceDbSeamSkipped::default();
    }
    let capture = capture_all(fixture, run_id, &projected);
    let base_snapshot_id = fixture
        .store
        .v2_head(fixture.binding.vehicle_id)
        .expect("head")
        .expect("base")
        .0;
    publish_planned_direct_successor(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        PlannedSuccessorRun {
            run_id,
            source_id: fixture.binding.account_id,
            imported_at_ms: at_ms,
            base_snapshot_id,
            minimum_free_bytes: 0,
            fingerprint,
            geofences: &[],
            materialised_car: &fixture.car,
            materialised_drives: &projected.snapshot.drives,
            materialised_charges: &projected.snapshot.charges,
            standalone_history: None,
            charge_sample_stage: Some(&sample_stage),
        },
        &fixture.binding,
        &fixture.car,
        capture,
        &mut planned,
    )
    .expect("publication");
    planned.seam.skipped
}

/// The Hub's window `[T, T + 1 h)`, handed back, with these charges
/// (id, start, end) and samples (id, charge, instant) as the collector
/// stores and journals them, published to clients as live sync.
fn collect(fixture: &Fixture, charges: &[(i64, i64, i64)], samples: &[(i64, i64, i64)]) {
    hub_charges(fixture, (1, T, T + HOUR), charges, samples, &[]);
}

/// The Hub's window `(seq, start, end)`, handed back, with these charges
/// (id, start, end), samples (id, charge, instant) and standalone positions
/// (id, instant) as the collector stores and journals them, published to
/// clients as live sync. Each sample carries the charger power, energy and
/// range the collector reads while charging.
pub(super) fn hub_charges(
    fixture: &Fixture,
    window: (i64, i64, i64),
    charges: &[(i64, i64, i64)],
    samples: &[(i64, i64, i64)],
    positions: &[(i64, i64)],
) {
    let template = project_vehicle(
        &charge_history(vec![source_process(1, T, T + MINUTE)], vec![]),
        CAR,
    )
    .expect("projection")
    .snapshot
    .charges[0]
        .clone();
    let vehicle = fixture.binding.vehicle_id.to_string();
    let mut connection = fixture.store.open().expect("catalogue");
    let transaction = connection.transaction().expect("transaction");
    transaction
        .execute(
            "INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, sealed)
             VALUES (?1, ?2, ?3, ?4, '[]', 'handback')",
            params![window.0, format!("grant-{}", window.0), window.1, window.2],
        )
        .expect("coverage");
    let journal = |entity: &str, id: i64, json: &str| {
        let revision: i64 = transaction
            .query_row(
                "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1
                 RETURNING next_revision - 1",
                params![vehicle.as_str()],
                |row| row.get(0),
            )
            .expect("revision");
        transaction
            .execute(
                "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
                    operation, payload_json, published, claimed_until_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'upsert', ?6, 0, 0)",
                params![vehicle.as_str(), revision, entity, id, CAR, json],
            )
            .expect("mutation");
    };
    for (id, start_ms, end_ms) in charges {
        let mut charge = template.clone();
        charge.id = *id;
        charge.start_date_ms = *start_ms;
        charge.end_date_ms = Some(*end_ms);
        let json = serde_json::to_string(&charge).expect("charge json");
        transaction
            .execute(
                "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(vehicle_id, charge_id) DO UPDATE SET car_id = excluded.car_id, charge_json = excluded.charge_json",
                params![vehicle.as_str(), id, CAR, json],
            )
            .expect("Hub charge");
        journal("charge", *id, &json);
    }
    for (id, charge, at_ms) in samples {
        let mut sample = crate::source_db_projection::project_charge_sample(&source_sample(
            *id, *charge, *at_ms,
        ));
        sample.charger_power_kw = Some(11.0);
        sample.charge_energy_added_kwh = Some(2.5);
        sample.ideal_range_km = Some(310.0);
        let json = serde_json::to_string(&sample).expect("sample json");
        transaction
            .execute(
                "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![vehicle.as_str(), id, charge, json],
            )
            .expect("Hub sample");
        journal("charge_sample", *id, &json);
    }
    for (id, at_ms) in positions {
        let position = crate::lifecycle::imported_position(&source_position(*id, None, *at_ms));
        let json = serde_json::to_string(&position).expect("position json");
        transaction
            .execute(
                "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
                 VALUES (?1, ?2, NULL, ?3, ?4)",
                params![vehicle.as_str(), id, CAR, json],
            )
            .expect("Hub position");
        journal("position", *id, &json);
    }
    transaction.commit().expect("commit");
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        fixture.binding.vehicle_id,
    )
    .expect("live sync of the Hub's collection");
}

/// One pack's charges (id, start, end), samples (id, charge, instant) and
/// tombstones (entity, id).
#[derive(Debug, Default)]
pub(super) struct ChargeRows {
    charges: Vec<(i64, i64, Option<i64>)>,
    samples: Vec<(i64, i64, i64)>,
    tombstones: Vec<(String, i64)>,
}

pub(super) fn charge_rows(store: &HubStore, digest: Sha256Digest) -> ChargeRows {
    let path = ProjectionPackWriter::new(store.packs_dir()).content_path(digest);
    let sqlite =
        zstd::stream::decode_all(std::fs::File::open(&path).expect("pack")).expect("pack bytes");
    let temporary = crate::private_tempdir().expect("inspection");
    let file = temporary.path().join("pack.sqlite");
    std::fs::write(&file, sqlite).expect("inspection copy");
    let connection = rusqlite::Connection::open(&file).expect("pack database");
    let has = |table: &str, column: &str| -> bool {
        connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
                params![table, column],
                |row| row.get(0),
            )
            .expect("schema")
    };
    let mut rows = ChargeRows::default();
    if has("charges", "start_date_ms") {
        let mut statement = connection
            .prepare("SELECT id, start_date_ms, end_date_ms FROM charges ORDER BY id")
            .expect("charges");
        rows.charges = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("charge rows")
            .collect::<Result<_, _>>()
            .expect("charge rows");
    }
    if has("charge_samples", "timestamp_ms") {
        let mut statement = connection
            .prepare("SELECT id, charge_process_id, timestamp_ms FROM charge_samples ORDER BY id")
            .expect("samples");
        rows.samples = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("sample rows")
            .collect::<Result<_, _>>()
            .expect("sample rows");
    }
    if has("tombstones", "entity") {
        let mut statement = connection
            .prepare("SELECT entity, entity_id FROM tombstones ORDER BY entity, entity_id")
            .expect("tombstones");
        rows.tombstones = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("tombstone rows")
            .collect::<Result<_, _>>()
            .expect("tombstone rows");
    }
    rows
}

/// Every advertised head of the vehicle in order: the base, then one entry
/// per delta (the seam's live sync and the import's packs alike).
pub(super) fn charge_heads(store: &HubStore, vehicle_id: Uuid) -> Vec<ChargeRows> {
    let lineage = store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage")
        .expect("published lineage");
    let mut base = ChargeRows::default();
    for pack in &lineage.base.packs {
        let rows = charge_rows(store, pack.sha256);
        base.charges.extend(rows.charges);
        base.samples.extend(rows.samples);
        base.tombstones.extend(rows.tombstones);
    }
    let mut heads = vec![base];
    for delta in &lineage.deltas {
        heads.push(charge_rows(store, delta.pack.sha256));
    }
    heads
}

/// A client's mirror of one vehicle's charges and samples.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct ChargeClient {
    pub(super) charges: BTreeMap<i64, (i64, Option<i64>)>,
    pub(super) samples: BTreeMap<i64, (i64, i64)>,
}

impl ChargeClient {
    pub(super) fn apply(&mut self, rows: &ChargeRows) {
        for (id, start, end) in &rows.charges {
            self.charges.insert(*id, (*start, *end));
        }
        for (id, charge, at) in &rows.samples {
            self.samples.insert(*id, (*charge, *at));
        }
        for (entity, id) in &rows.tombstones {
            if entity == "charge" {
                self.charges.remove(id);
            } else if entity == "charge_sample" {
                self.samples.remove(id);
            }
        }
    }

    /// No two charges overlap by more than the seam's slack, or by half of a
    /// short one.
    pub(super) fn assert_each_charge_once(&self, at: &str) {
        let charges: Vec<_> = self.charges.iter().collect();
        for (index, (a, (a_start, a_end))) in charges.iter().enumerate() {
            for (b, (b_start, b_end)) in &charges[index + 1..] {
                let a_end = a_end.unwrap_or(*a_start);
                let b_end = b_end.unwrap_or(*b_start);
                let overlap = a_end.min(b_end) - a_start.max(b_start);
                let shorter = (a_end - *a_start).min(b_end - *b_start);
                assert!(
                    overlap <= SEAM_SLACK_MS
                        && (shorter > SEAM_SLACK_MS || overlap <= 0 || overlap * 2 < shorter),
                    "{at}: charges {a} and {b} are the same session"
                );
            }
        }
    }
}

/// Every head, for a fresh client at each head and for a client that held
/// the heads up to `existing_at` and then applies the rest one by one;
/// returns the client at the last head.
fn assert_every_head_holds_each_charge_once(fixture: &Fixture, existing_at: usize) -> ChargeClient {
    let all = charge_heads(&fixture.store, fixture.binding.vehicle_id);
    for end in 1..=all.len() {
        let mut client = ChargeClient::default();
        for rows in &all[..end] {
            client.apply(rows);
        }
        client.assert_each_charge_once(&format!("fresh client at head {end}"));
    }
    let mut client = ChargeClient::default();
    for rows in &all[..existing_at] {
        client.apply(rows);
    }
    for (index, rows) in all[existing_at..].iter().enumerate() {
        client.apply(rows);
        client.assert_each_charge_once(&format!("existing client at head {}", existing_at + index));
    }
    client
}

pub(super) fn store_charges(store: &HubStore, vehicle_id: Uuid) -> BTreeMap<i64, (i64, Option<i64>)> {
    let connection = store.open().expect("catalogue");
    let mut statement = connection
        .prepare(
            "SELECT charge_id,
                    CAST(json_extract(charge_json, '$.start_date_ms') AS INTEGER),
                    CAST(json_extract(charge_json, '$.end_date_ms') AS INTEGER)
               FROM materialised_charges WHERE vehicle_id = ?1",
        )
        .expect("charges");
    statement
        .query_map(params![vehicle_id.to_string()], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })
        .expect("charge rows")
        .collect::<Result<_, _>>()
        .expect("charge rows")
}

fn store_samples(store: &HubStore, vehicle_id: Uuid) -> BTreeMap<i64, (i64, i64)> {
    let connection = store.open().expect("catalogue");
    let mut statement = connection
        .prepare(
            "SELECT sample_id, charge_id,
                    CAST(json_extract(sample_json, '$.charge_process_id') AS INTEGER),
                    CAST(json_extract(sample_json, '$.timestamp_ms') AS INTEGER)
               FROM materialised_charge_samples WHERE vehicle_id = ?1",
        )
        .expect("samples");
    statement
        .query_map(params![vehicle_id.to_string()], |row| {
            let (id, charge, json_charge, at): (i64, i64, i64, i64) =
                (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
            assert_eq!(charge, json_charge, "sample {id}: key and row agree");
            Ok((id, (charge, at)))
        })
        .expect("sample rows")
        .collect::<Result<_, _>>()
        .expect("sample rows")
}

fn charge_links(store: &HubStore, vehicle_id: Uuid) -> BTreeMap<i64, i64> {
    let connection = store.open().expect("catalogue");
    let mut statement = connection
        .prepare(
            "SELECT loser_id, winner_id FROM import_seam_links
              WHERE vehicle_id = ?1 AND entity = 'charge'",
        )
        .expect("links");
    statement
        .query_map(params![vehicle_id.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("link rows")
        .collect::<Result<_, _>>()
        .expect("link rows")
}

/// Replays `history` and checks that nothing changes: no new journal entry,
/// the same charges, samples and links, nothing seam-skipped (unchanged rows
/// are not read again).
fn assert_replay_changes_nothing(fixture: &Fixture, history: &SourceDbHistory, at_ms: i64) {
    let vehicle_id = fixture.binding.vehicle_id;
    let journalled = mutation_count(&fixture.store, vehicle_id);
    let charges = store_charges(&fixture.store, vehicle_id);
    let samples = store_samples(&fixture.store, vehicle_id);
    let links = charge_links(&fixture.store, vehicle_id);
    assert_eq!(import(fixture, history, at_ms), SourceDbSeamSkipped::default());
    assert_eq!(mutation_count(&fixture.store, vehicle_id), journalled);
    assert_eq!(store_charges(&fixture.store, vehicle_id), charges);
    assert_eq!(store_samples(&fixture.store, vehicle_id), samples);
    assert_eq!(charge_links(&fixture.store, vehicle_id), links);
}

const H1: i64 = HUB_ID_BASE + 1;
const H2: i64 = HUB_ID_BASE + 2;
const H3: i64 = HUB_ID_BASE + 3;

#[test]
fn charge_review_unchanged_reimport_preserves_owner_price() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut priced = source_process(22, T + HOUR, T + HOUR + MINUTE);
    priced.cost = Some(4.20);
    priced.charge_energy_used_kwh = Some(5.0);
    let mut same_price = source_process(23, T + HOUR + MINUTE, T + HOUR + 2 * MINUTE);
    same_price.cost = Some(6.00);
    let mut history = charge_history(
        vec![source_process(21, T, T + MINUTE), priced, same_price],
        vec![],
    );
    import(&fixture, &history, T + HOUR);
    fixture
        .store
        .set_charge_cost(vehicle, 21, 18.40)
        .expect("owner price");
    fixture
        .store
        .set_charge_cost_rate(vehicle, 22, 2.0, crate::hub_pack::GeofenceBillingType::PerKwh)
        .expect("owner rate");
    let journalled = mutation_count(&fixture.store, vehicle);
    fixture
        .store
        .set_charge_cost(vehicle, 23, 6.00)
        .expect("owner confirms the existing total");
    assert_eq!(mutation_count(&fixture.store, vehicle), journalled);

    import(&fixture, &history, T + 2 * HOUR);
    let reopened = HubStore::open_read_only(fixture._temporary.path()).expect("reopen owner prices");
    let assert_owner_prices = |store: &HubStore| {
        let charge = |id| {
            store
                .materialised_charge_for_vehicle(vehicle, id)
                .expect("read charge")
                .expect("materialised charge")
        };
        assert_eq!(charge(21).cost, Some(18.40));
        let priced = charge(22);
        assert_eq!(priced.cost, Some(10.0));
        assert_eq!(priced.cost_per_unit, Some(2.0));
        assert_eq!(charge(23).cost, Some(6.00));
    };
    assert_owner_prices(&reopened);

    history.charging_processes[0].cost = Some(5.00);
    history.charging_processes[1].cost = None;
    history.charging_processes[2].cost = None;
    import(&fixture, &history, T + 3 * HOUR);
    assert_owner_prices(&reopened);
}

#[test]
fn charge_review_source_price_cleared_on_reimport() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut charge = source_process(21, T, T + MINUTE);
    charge.cost = Some(4.20);
    let stored_cost = || {
        fixture
            .store
            .materialised_charge_for_vehicle(vehicle, 21)
            .expect("read charge")
            .expect("materialised charge")
            .cost
    };

    import(
        &fixture,
        &charge_history(vec![charge.clone()], vec![]),
        T + HOUR,
    );
    assert_eq!(stored_cost(), Some(4.20));

    charge.cost = None;
    import(&fixture, &charge_history(vec![charge], vec![]), T + 2 * HOUR);
    assert_eq!(stored_cost(), None);
}

fn read_priced_charge(fixture: &Fixture, id: i64) -> ProjectionCharge {
    fixture
        .store
        .materialised_charge_for_vehicle(fixture.binding.vehicle_id, id)
        .expect("read charge")
        .expect("materialised charge")
}

fn dec3_published_charge(fixture: &Fixture, pack: &crate::protocol::TransportPack) -> ProjectionCharge {
    let fold = crate::hub_pack::LineageFold::create_for_charges(
        fixture.store.packs_dir(),
        fixture.binding.clone(),
    )
    .expect("read paired pack");
    let path = ProjectionPackWriter::new(fixture.store.packs_dir()).content_path(pack.sha256);
    if pack.sequence.from_exclusive == pack.sequence.to_inclusive {
        fold.apply_base_pack(pack, &path).expect("read paired base");
    } else {
        fold.apply_delta_pack(pack, &path).expect("apply paired delta");
    }
    let mut charge = None;
    fold.for_each_source_charge_summary::<crate::hub_pack::LineageFoldError>(HUB_ID_BASE, |row| {
        if row.id == 21 {
            charge = Some(row);
        }
        Ok(())
    })
    .expect("read published charge");
    charge.expect("pack carries the charge correction")
}

#[test]
fn dec3_fix_paired_delta_matches_the_corrected_owner_priced_charge() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut charge = source_process(21, T, T + MINUTE);
    charge.cost = Some(4.20);
    charge.charge_energy_used_kwh = Some(5.0);
    let mut history = charge_history(vec![charge], vec![]);
    import(&fixture, &history, T + HOUR);
    let owner = fixture
        .store
        .set_charge_cost_rate(vehicle, 21, 2.0, crate::hub_pack::GeofenceBillingType::PerKwh)
        .expect("owner rate");

    history.charging_processes[0].end_date_ms = Some(T + 2 * MINUTE);
    history.charging_processes[0].cost = Some(6.20);
    import(&fixture, &history, T + 2 * HOUR);
    let local = read_priced_charge(&fixture, 21);
    assert_eq!(local.end_date_ms, Some(T + 2 * MINUTE));
    assert_eq!(local.cost, owner.cost);
    assert_eq!(local.billing_type, owner.billing_type);
    assert_eq!(local.cost_per_unit, owner.cost_per_unit);
    assert_eq!(local.session_fee, owner.session_fee);

    let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap().unwrap();
    let correction = &lineage.deltas.last().expect("import delta").pack;
    assert_eq!(dec3_published_charge(&fixture, correction), local);
}

#[test]
fn charge_followup_source_correction_allows_base_replacement_at_pack_limit() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut charge = source_process(21, T, T + MINUTE);
    import(
        &fixture,
        &charge_history(
            vec![charge.clone(), source_process(22, T + HOUR, T + HOUR + MINUTE)],
            vec![],
        ),
        T + 2 * HOUR,
    );
    charge.end_date_ms = Some(T + 2 * MINUTE);
    import(
        &fixture,
        &charge_history(vec![charge.clone()], vec![]),
        T + 3 * HOUR,
    );
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle,
    )
    .expect("publish any queued mutations");
    assert_eq!(
        store_charges(&fixture.store, vehicle).get(&21),
        Some(&(T, charge.end_date_ms))
    );
    assert!(
        live_heads(&fixture.store, vehicle).is_empty(),
        "source correction has no live span"
    );
    let heads = charge_heads(&fixture.store, vehicle);
    assert!(
        heads.last().unwrap().charges.contains(&(21, T, charge.end_date_ms)),
        "the import delta carries the correction"
    );
    assert!(heads.last().unwrap().tombstones.contains(&("charge".to_owned(), 22)));

    let pack_limit = fixture
        .store
        .v2_lineage_pack_count(vehicle)
        .expect("pack count");
    charge.end_date_ms = Some(T + 3 * MINUTE);
    let projected = project_vehicle(&charge_history(vec![charge], vec![]), CAR).expect("projection");
    let run_id = begin_run(&fixture, T + 4 * HOUR);
    let mut capture = capture_all(&fixture, run_id, &projected);
    let route = route_direct_successor(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle,
        CAR,
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        &mut capture,
        &fixture.binding,
        &fixture.car,
        pack_limit,
        |_| Ok(()),
    )
    .expect("route at the pack limit");
    assert!(matches!(route, DirectSuccessorRoute::NewBase(_)));
}

#[test]
fn charge_followup_unchanged_import_does_not_write_charge_samples() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let history = charge_history(
        vec![source_process(21, T, T + MINUTE)],
        vec![source_sample(2101, 21, T)],
    );
    import(&fixture, &history, T + HOUR);
    let connection = fixture.store.open().expect("catalogue");
    connection
        .execute_batch(
            "CREATE TRIGGER repeat_import_sample_insert BEFORE INSERT ON materialised_charge_samples
             BEGIN SELECT RAISE(ABORT, 'repeat import attempted to write a sample'); END;",
        )
        .expect("reject sample writes");
    import(&fixture, &history, T + 2 * HOUR);
    let samples = BTreeMap::from([(2101, (21, T))]);
    assert_eq!(store_samples(&fixture.store, vehicle), samples);

    connection
        .execute_batch(
            "DROP TRIGGER repeat_import_sample_insert;
             DELETE FROM materialised_charge_samples;",
        )
        .expect("simulate a missing read-model sample");
    import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(store_samples(&fixture.store, vehicle), samples);
}

#[test]
fn charge_followup_legacy_owner_price_survives_a_null_reimport() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut source_priced = source_process(22, T + HOUR, T + HOUR + MINUTE);
    source_priced.cost = Some(4.20);
    let mut history = charge_history(
        vec![source_process(21, T, T + MINUTE), source_priced],
        vec![],
    );
    import(&fixture, &history, T + 2 * HOUR);
    fixture
        .store
        .set_charge_cost(vehicle, 21, 18.40)
        .expect("owner price");
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle,
    )
    .expect("publish the owner's price");
    assert!(!live_heads(&fixture.store, vehicle).is_empty());

    let fixture = upgrade_legacy_charge_fixture(fixture);

    history.charging_processes[1].cost = None;
    import(&fixture, &history, T + 3 * HOUR);
    let cost = |id| {
        fixture
            .store
            .materialised_charge_for_vehicle(vehicle, id)
            .expect("read charge")
            .expect("materialised charge")
            .cost
    };
    assert_eq!(cost(21), Some(18.40));
    assert_eq!(cost(22), Some(4.20));
}

fn upgrade_legacy_charge_fixture(mut fixture: Fixture) -> Fixture {
    fixture
        .store
        .open()
        .expect("catalogue")
        .execute_batch(
            "ALTER TABLE materialised_charges DROP COLUMN owner_cost_set;
             PRAGMA user_version = 84;",
        )
        .expect("simulate the v84 catalogue");
    // Releasing the gate lets writable open run the catalogue migration.
    drop(fixture.gate);
    fixture.store = HubStore::initialize(fixture._temporary.path()).expect("upgrade from v84");
    fixture.store = HubStore::initialize(fixture._temporary.path()).expect("repeat the writable open");
    fixture.gate = fixture.store.try_acquire_publication_gate().expect("gate");
    fixture
}

#[test]
fn dec3_fix_legacy_rate_with_the_same_total_survives_a_null_reimport() {
    let fixture = fixture();
    let mut source = source_process(21, T, T + MINUTE);
    source.cost = Some(10.0);
    source.charge_energy_used_kwh = Some(5.0);
    let mut history = charge_history(vec![source], vec![]);
    import(&fixture, &history, T + HOUR);
    let owner = fixture
        .store
        .set_charge_cost_rate(fixture.binding.vehicle_id, 21, 2.0, crate::hub_pack::GeofenceBillingType::PerKwh)
        .expect("owner rate");
    assert_eq!(owner.cost, Some(10.0));
    let fixture = upgrade_legacy_charge_fixture(fixture);

    history.charging_processes[0].cost = None;
    import(&fixture, &history, T + 2 * HOUR);
    assert_eq!(read_priced_charge(&fixture, 21), owner);
    assert_replay_changes_nothing(&fixture, &history, T + 3 * HOUR);
    assert_eq!(read_priced_charge(&fixture, 21), owner);
}

#[test]
fn dec3_fix_rebased_lineage_keeps_legacy_price_on_a_null_reimport() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut source = source_process(21, T, T + MINUTE);
    source.cost = Some(4.20);
    let mut history = charge_history(vec![source], vec![]);
    import(&fixture, &history, T + HOUR);
    let owner = fixture.store.set_charge_cost(vehicle, 21, 18.40).expect("owner price");
    publish_sync_mutations_ahead_of_packs(&fixture.store, &fixture.gate, &fixture.cursor_key, vehicle)
        .expect("publish owner price");
    let rebased = fixture.store.build_v2_lineage_rebase(
        &fixture.gate,
        vehicle,
        &fixture.cursor_key,
        crate::db::V2LineageRebaseLimits::default(),
        &|| false,
    )
    .expect("fold the owner price into a new base");
    fixture.store.commit_v2_lineage_rebase(&fixture.gate, &rebased).expect("commit rebase");
    let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap().unwrap();
    assert!(lineage.deltas.is_empty());
    let base = lineage.base.packs.iter().find(|pack| charge_rows(&fixture.store, pack.sha256)
        .charges.iter().any(|(id, _, _)| *id == 21)).expect("rebased charge pack");
    assert_eq!(dec3_published_charge(&fixture, base).cost, owner.cost);
    let fixture = upgrade_legacy_charge_fixture(fixture);

    history.charging_processes[0].cost = None;
    import(&fixture, &history, T + 2 * HOUR);
    assert_eq!(read_priced_charge(&fixture, 21), owner);
}

#[test]
fn dec3_fix2_source_correction_can_be_cleared_after_legacy_upgrade() {
    let fixture = fixture();
    let mut source = source_process(21, T, T + MINUTE);
    source.cost = Some(4.20);
    let mut history = charge_history(vec![source], vec![]);
    import(&fixture, &history, T + HOUR);
    let fixture = upgrade_legacy_charge_fixture(fixture);
    let marker = || {
        fixture
            .store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT owner_cost_set FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = 21",
                [fixture.binding.vehicle_id.to_string()],
                |row| row.get::<_, i64>(0),
            )
            .expect("read charge price marker")
    };
    assert_eq!(marker(), 2);

    history.charging_processes[0].cost = Some(6.20);
    import(&fixture, &history, T + 2 * HOUR);
    assert_eq!(read_priced_charge(&fixture, 21).cost, Some(6.20));
    assert_eq!(marker(), 0);

    history.charging_processes[0].cost = None;
    import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(read_priced_charge(&fixture, 21).cost, None);
}

#[test]
fn dec3_fix2_equal_non_null_source_total_preserves_legacy_tariff() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let mut source = source_process(21, T, T + MINUTE);
    source.cost = Some(10.0);
    source.charge_energy_used_kwh = Some(5.0);
    let mut history = charge_history(vec![source], vec![]);
    import(&fixture, &history, T + HOUR);
    let owner = fixture
        .store
        .set_charge_cost_rate(vehicle, 21, 2.0, crate::hub_pack::GeofenceBillingType::PerKwh)
        .expect("owner rate");
    assert_eq!(owner.cost, history.charging_processes[0].cost);
    let fixture = upgrade_legacy_charge_fixture(fixture);

    let corrected_end = T + 2 * MINUTE;
    history.charging_processes[0].end_date_ms = Some(corrected_end);
    import(&fixture, &history, T + 2 * HOUR);
    let local = read_priced_charge(&fixture, 21);
    assert_eq!(local.end_date_ms, Some(corrected_end));
    assert_eq!(local.cost, owner.cost);
    assert_eq!(local.billing_type, owner.billing_type);
    assert_eq!(local.cost_per_unit, owner.cost_per_unit);
    assert_eq!(local.session_fee, owner.session_fee);

    let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap().unwrap();
    let correction = &lineage.deltas.last().expect("import delta").pack;
    assert_eq!(dec3_published_charge(&fixture, correction), local);
}

#[test]
fn charge_review_imported_open_charge_keeps_later_hub_samples() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let source = fixture.binding.account_id;
    let start = T - MINUTE;
    let end = T + 30 * MINUTE;
    let mut open = source_process(21, start, end);
    open.end_date_ms = None;
    import(&fixture, &charge_history(vec![open.clone()], vec![]), T - 1);
    assert_eq!(store_charges(&fixture.store, vehicle)[&21], (start, None));
    fixture
        .store
        .seed_imported_open_session(
            source,
            vehicle,
            CAR,
            &SourceDbOpenSession {
                car_id: CAR,
                charge: Some(open),
                ..Default::default()
            },
            T - 1,
        )
        .expect("imported lifecycle tail");
    super::seam_repair_packs::window(&fixture, 1, T, T + HOUR);
    let instant = T + MINUTE;
    let sample =
        crate::source_db_projection::project_charge_sample(&source_sample(H1, 21, instant));
    fixture.store.open().unwrap().execute(
        "INSERT INTO lifecycle_open_rows
         (source_id, source_table, source_row_id, vehicle_id, car_id, domain, parent_source_row_id, row_json)
         VALUES (?1, 'charges', ?2, ?3, ?4, 'charge_sample', 21, ?5)",
        params![source.to_string(), H1, vehicle.to_string(), CAR, serde_json::to_string(&sample).unwrap()],
    ).expect("later Hub sample");

    import(
        &fixture,
        &charge_history(vec![source_process(21, start, end)], vec![]),
        T + 2 * HOUR,
    );
    assert_eq!(
        store_charges(&fixture.store, vehicle)[&21],
        (start, Some(end))
    );
    assert_eq!(
        store_samples(&fixture.store, vehicle).get(&H1),
        Some(&(21, instant))
    );
    assert!(
        fixture
            .store
            .open_charge_samples(vehicle, 21)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn charge_review_handback_moves_source_sample_off_deleted_charge() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let instant = T - 5 * MINUTE;
    let history = charge_history(
        vec![source_process(21, T - 10 * MINUTE, T + 20 * MINUTE)],
        vec![source_sample(2101, 21, instant), source_sample(2102, 21, T)],
    );
    import(&fixture, &history, T - 30 * MINUTE);
    assert_eq!(
        store_samples(&fixture.store, vehicle).get(&2101),
        Some(&(21, instant))
    );
    hub_charges(
        &fixture,
        (1, T, T + HOUR),
        &[(H1, T, T + 50 * MINUTE)],
        &[(H1, H1, T + 30 * MINUTE)],
        &[(H2, T + MINUTE)],
    );
    let projected = project_vehicle(&history, CAR).unwrap();

    let (_, committed, _) = fixture
        .store
        .import_seam_for_handback_with_stored_rows(
            &fixture.gate,
            vehicle,
            CAR,
            &projected.snapshot.drives,
            &projected.snapshot.charges,
        )
        .expect("handback");
    assert!(committed);
    assert!(
        fixture
            .store
            .materialised_charge_for_vehicle(vehicle, 21)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        store_samples(&fixture.store, vehicle),
        BTreeMap::from([(2101, (H1, instant)), (H1, (H1, T + 30 * MINUTE)),])
    );
}

#[test]
fn charge_review_upgrade_backfills_published_charges_offline() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let history = charge_history(
        vec![
            source_process(21, T, T + 10 * MINUTE),
            source_process(22, T + HOUR, T + 2 * HOUR),
        ],
        vec![
            source_sample(2101, 21, T),
            source_sample(2201, 22, T + HOUR),
        ],
    );
    import(&fixture, &history, T + 3 * HOUR);
    let corrected = charge_history(
        vec![source_process(21, T, T + 20 * MINUTE)],
        vec![source_sample(2101, 21, T + MINUTE)],
    );
    import(&fixture, &corrected, T + 4 * HOUR);
    let connection = fixture.store.open().unwrap();
    connection
        .execute_batch(
            "DELETE FROM materialised_charge_samples;
         DELETE FROM materialised_charges;
         DELETE FROM hub_metadata WHERE key = 'import_charge_history_backfill_v1';",
        )
        .expect("pre-upgrade read model");
    drop(connection);
    drop(fixture.gate);

    let reopened = HubStore::initialize(fixture._temporary.path()).expect("offline upgrade");
    assert_eq!(
        store_charges(&reopened, vehicle),
        BTreeMap::from([(21, (T, Some(T + 20 * MINUTE)))])
    );
    assert_eq!(
        store_samples(&reopened, vehicle),
        BTreeMap::from([(2101, (21, T + MINUTE))])
    );
}

/// A car whose packs were folded is done, also while another car's pack is
/// missing: a charge a history refresh removed later, which its packs still
/// hold, must not come back at the next start.
#[test]
fn charge_backfill_folds_a_car_once_while_another_car_is_owed() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    let history = charge_history(
        vec![
            source_process(21, T, T + 10 * MINUTE),
            source_process(22, T + HOUR, T + 2 * HOUR),
        ],
        vec![
            source_sample(2101, 21, T),
            source_sample(2201, 22, T + HOUR),
        ],
    );
    import(&fixture, &history, T + 3 * HOUR);

    let other = fixture
        .store
        .register_vehicle(&VehicleDescriptor::new(fixture.binding.account_id, "import-seam-other-car"), T)
        .expect("other vehicle");
    let binding = ProjectionBinding { vehicle_id: other.vehicle_id, ..fixture.binding.clone() };
    let projected = project_vehicle(&base_history(), CAR).expect("other projection");
    let sequence = fixture
        .store
        .reserve_next_full_snapshot_sequence(&fixture.gate, other.vehicle_id)
        .expect("other sequence");
    let request = ProjectionPackRequest {
        pack_id: Uuid::new_v4(),
        snapshot_id: Uuid::new_v4(),
        ordinal: 0,
        binding: binding.clone(),
        sequence: SequenceRange { from_exclusive: sequence, to_inclusive: sequence },
        snapshot: &projected.snapshot,
    };
    let writer = ProjectionPackWriter::new(fixture.store.packs_dir());
    let pack = writer
        .write_full_snapshot_with_states_and_updates(&request, &[], &[])
        .expect("other pack");
    let manifest = request
        .signed_manifest_with_states_and_updates(&pack, &[], &[], &fixture.cursor_key)
        .expect("other manifest");
    fixture
        .store
        .finalize_import_snapshot_with_binding(&manifest, Sha256Digest::of_bytes(b"other-car"), &[], &binding)
        .expect("other base");
    std::fs::remove_file(writer.content_path(manifest.chunks[0].sha256)).expect("lose the other pack");

    let connection = fixture.store.open().unwrap();
    connection
        .execute_batch(
            "DELETE FROM materialised_charge_samples;
         DELETE FROM materialised_charges;
         DELETE FROM hub_metadata WHERE key = 'import_charge_history_backfill_v1';",
        )
        .expect("pre-upgrade read model");
    drop(connection);
    drop(fixture.gate);

    let charges = |store: &HubStore| store_charges(store, vehicle).into_keys().collect::<Vec<_>>();
    let upgraded = HubStore::initialize(fixture._temporary.path()).expect("start without the other pack");
    assert_eq!(charges(&upgraded), [21, 22], "the healthy car is complete");
    let connection = upgraded.open().unwrap();
    connection
        .execute_batch(
            "DELETE FROM materialised_charge_samples WHERE charge_id = 22;
         DELETE FROM materialised_charges WHERE charge_id = 22;",
        )
        .expect("the recorder deleted a charge");
    drop(connection);
    drop(upgraded);

    let restarted = HubStore::initialize(fixture._temporary.path()).expect("second start");
    assert_eq!(charges(&restarted), [21], "the deleted charge stays gone");
    assert_eq!(store_samples(&restarted, vehicle).into_keys().collect::<Vec<_>>(), [2101]);
}

/// The source's charge 21 starts inside the window and crosses its end; the
/// Hub's H1 is its part inside. The source's extent covers the Hub's, so it
/// is stored once, as 21: H1 goes with a tombstone ahead of the packs, its
/// samples stay (inside coverage) and move to 21, and the source sample
/// inside coverage is not packed.
#[test]
fn import_seam_charge_across_an_edge_is_stored_once() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[(H1, T + 50 * MINUTE, T + HOUR)],
        &[(H1, H1, T + 52 * MINUTE), (H2, H1, T + 58 * MINUTE)],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let history = charge_history(
        vec![source_process(21, T + 50 * MINUTE, T + 80 * MINUTE)],
        vec![
            source_sample(2101, 21, T + 52 * MINUTE),
            source_sample(2102, 21, T + 70 * MINUTE),
        ],
    );
    let skipped = import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(
        skipped,
        SourceDbSeamSkipped {
            charge_samples: 1,
            ..SourceDbSeamSkipped::default()
        }
    );

    // The public HTTP history routes read the materialised history tables.
    // They must agree with the latest published head and the source archive.
    let page = fixture
        .store
        .materialised_charges_page(vehicle_id, 0, i64::MAX, None, 10)
        .expect("public charge page");
    assert_eq!(page.iter().map(|charge| charge.id).collect::<Vec<_>>(), [21]);
    let detail = fixture
        .store
        .materialised_charge_for_vehicle(vehicle_id, 21)
        .expect("public charge detail")
        .expect("imported source charge is publicly addressable");
    assert_eq!(detail.end_date_ms, Some(T + 80 * MINUTE));
    assert_eq!(
        store_samples(&fixture.store, vehicle_id),
        BTreeMap::from([
            (H1, (21, T + 52 * MINUTE)),
            (H2, (21, T + 58 * MINUTE)),
            (2102, (21, T + 70 * MINUTE)),
        ])
    );
    let public_samples = fixture
        .store
        .charge_samples_page(vehicle_id, 21, 0, i64::MAX, None, 10)
        .expect("public charge samples");
    assert_eq!(
        public_samples
            .iter()
            .map(|sample| (sample.id, sample.charge_process_id))
            .collect::<Vec<_>>(),
        [(H1, 21), (H2, 21), (2102, 21)]
    );
    assert_eq!(charge_links(&fixture.store, vehicle_id), BTreeMap::from([(H1, 21)]));
    // The tombstone of H1 is at a head before the pack that carries 21.
    let all = charge_heads(&fixture.store, vehicle_id);
    let tombstoned = all
        .iter()
        .position(|rows| rows.tombstones.contains(&("charge".to_owned(), H1)))
        .expect("H1's tombstone");
    let packed = all
        .iter()
        .position(|rows| rows.charges.iter().any(|row| row.0 == 21))
        .expect("charge 21 packed");
    assert!(collected <= tombstoned && tombstoned < packed);
    let import_samples: Vec<_> = all[packed..]
        .iter()
        .flat_map(|rows| rows.samples.clone())
        .collect();
    assert_eq!(import_samples, vec![(2102, 21, T + 70 * MINUTE)]);

    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(
        client.charges,
        BTreeMap::from([(21, (T + 50 * MINUTE, Some(T + 80 * MINUTE)))])
    );
    assert_eq!(
        client.samples,
        BTreeMap::from([
            (2102, (21, T + 70 * MINUTE)),
            (H1, (21, T + 52 * MINUTE)),
            (H2, (21, T + 58 * MINUTE)),
        ])
    );

    // Replaying an unchanged source fingerprint repairs a stale restored
    // catalogue without publishing a second head or rewriting Hub samples.
    let head_before_repair = fixture
        .store
        .v2_head(vehicle_id)
        .expect("head")
        .expect("published head");
    let mutations_before_repair = mutation_count(&fixture.store, vehicle_id);
    {
        let mut connection = fixture.store.open().expect("catalogue");
        let transaction = connection.transaction().expect("transaction");
        transaction
            .execute(
                "DELETE FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = 21",
                params![vehicle_id.to_string()],
            )
            .expect("remove stale source charge projection");
        transaction
            .execute(
                "DELETE FROM materialised_charge_samples WHERE vehicle_id = ?1 AND sample_id = 2102",
                params![vehicle_id.to_string()],
            )
            .expect("remove stale source sample projection");
        transaction.commit().expect("commit stale projection");
    }
    assert_eq!(
        import(&fixture, &history, T + 4 * HOUR),
        SourceDbSeamSkipped::default()
    );
    assert_eq!(
        fixture
            .store
            .v2_head(vehicle_id)
            .expect("head")
            .expect("published head"),
        head_before_repair
    );
    assert_eq!(mutation_count(&fixture.store, vehicle_id), mutations_before_repair);
    assert_eq!(
        fixture
            .store
            .materialised_charges_page(vehicle_id, 0, i64::MAX, None, 10)
            .expect("repaired public charge page")
            .iter()
            .map(|charge| charge.id)
            .collect::<Vec<_>>(),
        [21]
    );
    assert_eq!(
        store_samples(&fixture.store, vehicle_id),
        BTreeMap::from([
            (H1, (21, T + 52 * MINUTE)),
            (H2, (21, T + 58 * MINUTE)),
            (2102, (21, T + 70 * MINUTE)),
        ])
    );
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);
}

#[test]
fn planned_physical_charge_stage_heals_without_replanning_children() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    let hub_charge = HUB_ID_BASE + 21;
    let history = charge_history(
        vec![source_process(21, T - 10 * MINUTE, T + 20 * MINUTE)],
        vec![source_sample(2101, 21, T - 5 * MINUTE), source_sample(2102, 21, T + 5 * MINUTE)],
    );
    import(&fixture, &history, T - 30 * MINUTE);
    hub_charges(
        &fixture, (1, T, T + HOUR),
        &[(hub_charge, T, T + 50 * MINUTE)],
        &[(H1, hub_charge, T + 30 * MINUTE)],
        &[(HUB_ID_BASE + 2100, T + MINUTE)],
    );
    import(&fixture, &history, T + 3 * HOUR);
    let projected = project_vehicle(&history, CAR).expect("projection");
    let planned = plan(&fixture, &projected);
    let root = crate::private_tempdir().expect("stage root");
    let mut stage = super::seam_physical_route::history_stage(root.path(), "planned", &history);
    plan_physical_stage(&fixture.store, &fixture.binding, stage.stage_mut(), &planned.seam.packs, None)
        .expect("production physical seam planning");
    let before = store_samples(&fixture.store, vehicle_id);
    assert_eq!(before.get(&2101), Some(&(hub_charge, T - 5 * MINUTE)));
    assert!(!before.contains_key(&2102));
    fixture.store.open().unwrap().execute(
        "DELETE FROM materialised_charge_samples WHERE vehicle_id = ?1 AND sample_id = 2101",
        [vehicle_id.to_string()],
    ).unwrap();
    let run_id = begin_run(&fixture, T + 4 * HOUR);
    let mut direct = StagedProjectionPacks::new(vec![], projected.report, Sha256Digest::of_bytes(b"planned-stage"), vec![]);
    promote_unchanged_direct_import(
        &fixture.store, &fixture.gate, run_id, fixture.binding.account_id, vehicle_id,
        CAR, T + 4 * HOUR, &mut direct,
        Some(crate::db::DirectImportMaterialisation {
            car: &fixture.car,
            drives: &projected.snapshot.drives,
            charges: Some(&projected.snapshot.charges),
            standalone_history: None,
            charge_sample_stage: Some(stage.stage()),
            sample_pack_plan: Some(&planned.seam.packs),
            sample_stage_planned: true,
        }),
        None,
    ).expect("planned-stage promotion");
    assert_eq!(store_samples(&fixture.store, vehicle_id), before);
}

/// The source's charge 22 is the Hub's H1 inside the window: the Hub's
/// copy stands, 22 and its samples inside coverage are not packed, and the
/// decision is recorded. A later source time correction does not undo it.
#[test]
fn import_seam_charge_inside_a_window_is_the_hubs() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[(H1, T + 10 * MINUTE, T + 30 * MINUTE)],
        &[(H1, H1, T + 15 * MINUTE), (H2, H1, T + 25 * MINUTE)],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let charges = store_charges(&fixture.store, vehicle_id);
    let samples = store_samples(&fixture.store, vehicle_id);
    let history = charge_history(
        vec![source_process(22, T + 10 * MINUTE, T + 30 * MINUTE)],
        vec![
            source_sample(2201, 22, T + 15 * MINUTE),
            source_sample(2202, 22, T + 25 * MINUTE),
        ],
    );
    let skipped = import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(
        skipped,
        SourceDbSeamSkipped {
            charges: 1,
            charge_samples: 2,
            ..SourceDbSeamSkipped::default()
        }
    );
    assert_eq!(store_charges(&fixture.store, vehicle_id), charges);
    assert_eq!(store_samples(&fixture.store, vehicle_id), samples);
    assert_eq!(charge_links(&fixture.store, vehicle_id), BTreeMap::from([(22, H1)]));
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(client.charges.keys().copied().collect::<Vec<_>>(), vec![H1]);
    assert_eq!(client.samples.keys().copied().collect::<Vec<_>>(), vec![H1, H2]);
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);

    // The source corrects 22's times: the recorded link keeps it skipped.
    let corrected = charge_history(
        vec![source_process(22, T + 12 * MINUTE, T + 33 * MINUTE)],
        vec![
            source_sample(2201, 22, T + 16 * MINUTE),
            source_sample(2202, 22, T + 25 * MINUTE),
        ],
    );
    let skipped = import(&fixture, &corrected, T + 5 * HOUR);
    assert_eq!(skipped.charges, 1);
    assert_eq!(charge_links(&fixture.store, vehicle_id), BTreeMap::from([(22, H1)]));
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(client.charges.keys().copied().collect::<Vec<_>>(), vec![H1]);
    assert_eq!(store_charges(&fixture.store, vehicle_id), charges);
}

/// The source's open charge 23 continued live on the Hub through the
/// window (it keeps its source id; the Hub's samples have Hub ids). The
/// source later closed it earlier than the Hub did, so its copy does not
/// cover the stored extent: the stored row and every Hub sample stay, the
/// source copy is not packed, and only its sample outside coverage is.
#[test]
fn import_seam_inherited_charge_closed_earlier_keeps_hub_samples() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[(23, T - 20 * MINUTE, T + 40 * MINUTE)],
        &[
            (H1, 23, T + 5 * MINUTE),
            (H2, 23, T + 20 * MINUTE),
            (H3, 23, T + 35 * MINUTE),
        ],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let charges = store_charges(&fixture.store, vehicle_id);
    let samples = store_samples(&fixture.store, vehicle_id);
    let history = charge_history(
        vec![source_process(23, T - 20 * MINUTE, T + 5 * MINUTE)],
        vec![
            source_sample(2301, 23, T - 15 * MINUTE),
            source_sample(2302, 23, T + 2 * MINUTE),
        ],
    );
    let skipped = import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(
        skipped,
        SourceDbSeamSkipped {
            charges: 1,
            charge_samples: 1,
            ..SourceDbSeamSkipped::default()
        }
    );
    assert_eq!(store_charges(&fixture.store, vehicle_id), charges);
    let mut expected_samples = samples;
    expected_samples.insert(2301, (23, T - 15 * MINUTE));
    assert_eq!(store_samples(&fixture.store, vehicle_id), expected_samples);
    assert!(charge_links(&fixture.store, vehicle_id).is_empty(), "one id on both sides");
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(
        client.charges,
        BTreeMap::from([(23, (T - 20 * MINUTE, Some(T + 40 * MINUTE)))])
    );
    assert_eq!(
        client.samples,
        BTreeMap::from([
            (2301, (23, T - 15 * MINUTE)),
            (H1, (23, T + 5 * MINUTE)),
            (H2, (23, T + 20 * MINUTE)),
            (H3, (23, T + 35 * MINUTE)),
        ])
    );
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);
}

/// The other side of the inherited rule: the source saw the whole session,
/// so its copy covers the stored extent and replaces the stored row in the
/// store and on clients, under the same id; the Hub's samples inside
/// coverage stay.
#[test]
fn import_seam_inherited_charge_the_source_covers_takes_the_source_copy() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[(23, T - 20 * MINUTE, T + 30 * MINUTE)],
        &[(H1, 23, T + 10 * MINUTE)],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let history = charge_history(
        vec![source_process(23, T - 20 * MINUTE, T + 45 * MINUTE)],
        vec![source_sample(2301, 23, T - 15 * MINUTE)],
    );
    assert_eq!(import(&fixture, &history, T + 3 * HOUR), SourceDbSeamSkipped::default());
    let covered = BTreeMap::from([(23, (T - 20 * MINUTE, Some(T + 45 * MINUTE)))]);
    assert_eq!(store_charges(&fixture.store, vehicle_id), covered);
    assert_eq!(
        store_samples(&fixture.store, vehicle_id),
        BTreeMap::from([(2301, (23, T - 15 * MINUTE)), (H1, (23, T + 10 * MINUTE))])
    );
    // The store's replacement goes out as live sync after the pack.
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle_id,
    )
    .expect("live sync");
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(client.charges, covered);
    assert_eq!(client.samples.keys().copied().collect::<Vec<_>>(), vec![2301, H1]);
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);
}

/// Samples go by instant whatever their charge's fate: the Hub's sample of
/// a charge that lost stays (inside coverage) and moves to the winner; a
/// Hub sample outside coverage goes with a tombstone though its charge is
/// kept; source samples outside coverage are packed and inside are not.
#[test]
fn import_seam_charge_samples_follow_the_instant_rule() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[(H1, T, T + 10 * MINUTE), (H2, T + 50 * MINUTE, T + 65 * MINUTE)],
        &[
            (H1, H1, T + 3 * MINUTE),
            (H2, H2, T + 55 * MINUTE),
            (H3, H2, T + 62 * MINUTE),
        ],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let history = charge_history(
        vec![source_process(24, T - 10 * MINUTE, T + 10 * MINUTE)],
        vec![
            source_sample(2401, 24, T - 5 * MINUTE),
            source_sample(2402, 24, T + 5 * MINUTE),
        ],
    );
    let skipped = import(&fixture, &history, T + 3 * HOUR);
    assert_eq!(
        skipped,
        SourceDbSeamSkipped {
            charge_samples: 1,
            ..SourceDbSeamSkipped::default()
        }
    );
    assert_eq!(
        store_charges(&fixture.store, vehicle_id),
        BTreeMap::from([(24, (T - 10 * MINUTE, Some(T + 10 * MINUTE))), (H2, (T + 50 * MINUTE, Some(T + 65 * MINUTE)))])
    );
    assert_eq!(
        store_samples(&fixture.store, vehicle_id),
        BTreeMap::from([(2401, (24, T - 5 * MINUTE)), (H1, (24, T + 3 * MINUTE)), (H2, (H2, T + 55 * MINUTE))])
    );
    let tombstones: Vec<_> = charge_heads(&fixture.store, vehicle_id)
        .into_iter()
        .flat_map(|rows| rows.tombstones)
        .collect();
    assert!(tombstones.contains(&("charge".to_owned(), H1)));
    assert!(tombstones.contains(&("charge_sample".to_owned(), H3)));
    assert!(!tombstones.contains(&("charge_sample".to_owned(), H1)));
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(client.charges.keys().copied().collect::<Vec<_>>(), vec![24, H2]);
    assert_eq!(
        client.samples,
        BTreeMap::from([
            (2401, (24, T - 5 * MINUTE)),
            (H1, (24, T + 3 * MINUTE)),
            (H2, (H2, T + 55 * MINUTE)),
        ])
    );
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);
}

/// One window with every case at once (a charge across its end, one inside
/// it, an inherited one the source closed earlier, and one after it), then
/// two replays of the same source: every charge is kept exactly once in the
/// store and on clients at every head, and the replays change nothing.
#[test]
fn import_seam_replay_after_a_window_keeps_every_charge() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(
        &fixture,
        &[
            (23, T - 20 * MINUTE, T + 8 * MINUTE),
            (H1, T + 15 * MINUTE, T + 30 * MINUTE),
            (H2, T + 50 * MINUTE, T + HOUR),
        ],
        &[
            (H1, 23, T + 5 * MINUTE),
            (H2, H1, T + 20 * MINUTE),
            (H3, H2, T + 55 * MINUTE),
        ],
    );
    let collected = charge_heads(&fixture.store, vehicle_id).len();
    let history = charge_history(
        vec![
            source_process(21, T + 50 * MINUTE, T + 80 * MINUTE),
            source_process(22, T + 15 * MINUTE, T + 30 * MINUTE),
            source_process(23, T - 20 * MINUTE, T + 2 * MINUTE),
            source_process(25, T + 2 * HOUR, T + 2 * HOUR + 30 * MINUTE),
        ],
        vec![
            source_sample(2101, 21, T + 70 * MINUTE),
            source_sample(2201, 22, T + 20 * MINUTE),
            source_sample(2301, 23, T - 10 * MINUTE),
            source_sample(2501, 25, T + 2 * HOUR + 5 * MINUTE),
        ],
    );
    import(&fixture, &history, T + 3 * HOUR);
    let expected = BTreeMap::from([
        (21, (T + 50 * MINUTE, Some(T + 80 * MINUTE))),
        (23, (T - 20 * MINUTE, Some(T + 8 * MINUTE))),
        (25, (T + 2 * HOUR, Some(T + 2 * HOUR + 30 * MINUTE))),
        (H1, (T + 15 * MINUTE, Some(T + 30 * MINUTE))),
    ]);
    let client = assert_every_head_holds_each_charge_once(&fixture, collected);
    assert_eq!(client.charges, expected);
    assert_eq!(
        charge_links(&fixture.store, vehicle_id),
        BTreeMap::from([(22, H1), (H2, 21)])
    );

    let existing = charge_heads(&fixture.store, vehicle_id).len();
    assert_replay_changes_nothing(&fixture, &history, T + 4 * HOUR);
    assert_replay_changes_nothing(&fixture, &history, T + 5 * HOUR);
    let client = assert_every_head_holds_each_charge_once(&fixture, existing);
    assert_eq!(client.charges, expected);
    assert_eq!(client.samples, store_samples(&fixture.store, vehicle_id));
    assert_eq!(
        client.samples.keys().copied().collect::<Vec<_>>(),
        vec![2101, 2301, 2501, H1, H2, H3]
    );
}

// The pack-side seam repair for charges (M03-T19); a child module so it
// shares these helpers.
#[path = "seam_repair_packs_charge_tests.rs"]
mod seam_repair_packs;

// The negotiated 1.4 route for charges and samples (M03-T21); a child module
// so it shares these helpers.
#[path = "seam_physical_route_charge_tests.rs"]
mod seam_physical_route;
