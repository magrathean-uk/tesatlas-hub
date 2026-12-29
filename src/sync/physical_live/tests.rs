// SPDX-License-Identifier: AGPL-3.0-only

//! Live overlay tests. The verifier below ports the App-side checks of a
//! \`teslatlas-physical-v3-delta-v1\` changed set (pack schema, metadata,
//! row roles, signed witnesses, root closure, signed scope, value
//! representation) and adds the 1.5 live rules, so a step the Hub builds is
//! judged by the rules the App applies.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{
    convert::SYNTH_POSITION_ID_BASE,
    row::{DELTA_SQL, LiveRow, LiveValue, RowBuilder},
    step::{LiveStepLimits, PrepareOutcome, PreparedLiveStep, StepContext},
    store::{
        ApplyOutcome, FoldBound, FoldReason, HeadSeed, LiveHeadIdentity, LiveStore, LiveStoreError, RotationReason,
        read_table,
    },
};
use crate::{
    db::SyncMutation,
    hub_pack::{PHYSICAL_TABLES_2_2, ProjectionBinding},
    manifest_signing::ManifestSigning,
    protocol::CursorKey,
};

const RAW: [&str; 11] = [
    "global_settings",
    "car_settings",
    "cars",
    "drives",
    "positions",
    "charging_processes",
    "charges",
    "addresses",
    "geofences",
    "states",
    "updates",
];
const EVIDENCE: [&str; 4] = ["row_roles", "tombstones", "affected_projected_ids", "impacted_roots"];
const HEAD_ID_BOUND: i64 = 1_000_000;

struct Fx {
    dir: tempfile::TempDir,
    vehicle: Uuid,
    binding: ProjectionBinding,
    key: CursorKey,
    head: LiveHeadIdentity,
    store: LiveStore,
    revision: i64,
    next_drive: i64,
    next_charge: i64,
    next_position: i64,
    next_sample: i64,
    next_state: i64,
    next_update: i64,
    all: Vec<SyncMutation>,
    seed: HeadSeed,
}

fn head_identity(n: u64) -> LiveHeadIdentity {
    LiveHeadIdentity {
        manifest_id: format!("manifest-{n}"),
        receipt_id: format!("receipt-{n}"),
        manifest_sha256: hex::encode(Sha256::digest(format!("manifest {n}"))),
        sequence: 40 + n,
        target_raw_sha256: hex::encode(Sha256::digest(format!("raw {n}"))),
    }
}

fn seed_rows() -> HeadSeed {
    let mut rows = Vec::new();
    let mut global = RowBuilder::new("global_settings", 1);
    global
        .text("unit_of_length", Some("km"))
        .text("unit_of_temperature", Some("C"))
        .text("unit_of_pressure", Some("bar"))
        .text("preferred_range", Some("ideal"))
        .text("language", Some("en"))
        .text("theme_mode", Some("system"))
        .int("inserted_at_pg_us", Some(1))
        .int("updated_at_pg_us", Some(2));
    rows.push(global.finish().unwrap());
    let mut settings = RowBuilder::new("car_settings", 1);
    for column in ["req_not_unlocked", "free_supercharging", "lfp_battery"] {
        settings.int(column, Some(0));
    }
    settings.int("suspend_min", Some(21)).int("suspend_after_idle_min", Some(15)).int("use_streaming_api", Some(1)).int("enabled", Some(1));
    rows.push(settings.finish().unwrap());
    let mut car = RowBuilder::new("cars", 1);
    car.int("eid", Some(11))
        .int("vid", Some(12))
        .text("vin", Some("5YJ3E1EA7KF000000"))
        .text("name", Some("Car"))
        .text("model", Some("3"))
        .float_bits("efficiency", Some(152.0))
        .int("display_priority", Some(1))
        .int("inserted_at_pg_us", Some(5))
        .int("updated_at_pg_us", Some(6))
        .int("settings_id", Some(1));
    rows.push(car.finish().unwrap());
    for (id, name) in [(1, "Home, 1 High Street"), (2, "Work, Station Road"), (3, "Shop, Market Square")] {
        let mut address = RowBuilder::new("addresses", id);
        address.text("display_name", Some(name)).int("inserted_at_pg_us", Some(7)).int("updated_at_pg_us", Some(8));
        rows.push(address.finish().unwrap());
    }
    let mut geofence = RowBuilder::new("geofences", 1);
    geofence
        .text("name", Some("Home"))
        .int("radius", Some(50))
        .text("billing_type", Some("per_kwh"))
        .int("inserted_at_pg_us", Some(9))
        .int("updated_at_pg_us", Some(10));
    rows.push(geofence.finish().unwrap());
    let mut update = RowBuilder::new("updates", 5);
    update.int("car_id", Some(1)).int("start_date_pg_us", Some(100)).int("end_date_pg_us", Some(200)).text("version", Some("2024.8"));
    rows.push(update.finish().unwrap());
    let max_ids = BTreeMap::from([
        ("drives", 1_000),
        ("charging_processes", 500),
        ("positions", HEAD_ID_BOUND),
        ("charges", 100_000),
        ("states", 100),
        ("updates", 5),
        ("addresses", 3),
    ]);
    HeadSeed::from_rows(rows, max_ids)
}

impl Fx {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("packs")).unwrap();
        let vehicle = Uuid::from_u128(0x1234);
        let binding = ProjectionBinding {
            installation_id: Uuid::from_u128(1),
            account_id: Uuid::from_u128(2),
            vehicle_id: vehicle,
            generation: 3,
            selected_car_id: 1,
        };
        let mut store = LiveStore::open(&dir.path().join("live.sqlite")).unwrap();
        let head = head_identity(1);
        let seed = seed_rows();
        store.activate_head(vehicle, &head, &seed, 0).unwrap();
        Self {
            dir,
            vehicle,
            binding,
            key: CursorKey::from_bytes([7; 32]),
            head,
            store,
            revision: 0,
            next_drive: 2_000,
            next_charge: 900,
            next_position: 1_100_000,
            next_sample: 200_000,
            next_state: 200,
            next_update: 50,
            all: Vec::new(),
            seed,
        }
    }

    fn packs(&self) -> PathBuf {
        self.dir.path().join("packs")
    }

    fn ctx(&self, limits: LiveStepLimits) -> StepContext<'_> {
        // The packs directory is created per call so a fixture reopened after
        // a restart still has it.
        std::fs::create_dir_all(self.packs()).unwrap();
        StepContext { binding: &self.binding, cursor_key: &self.key, packs_dir: self.dir.path().join("packs").leak_path(), minimum_free_bytes: 1 << 20, limits }
    }

    fn mutation(&mut self, entity: &str, entity_id: i64, payload: Json) -> SyncMutation {
        self.revision += 1;
        let mutation = SyncMutation {
            vehicle_id: self.vehicle,
            revision: self.revision,
            entity: entity.to_owned(),
            entity_id,
            car_id: 1,
            operation: "upsert".to_owned(),
            payload_json: payload.to_string(),
        };
        self.all.push(mutation.clone());
        mutation
    }

    fn position(&mut self, drive_id: Option<i64>, index: usize, start_ms: i64, seed: u64) -> (i64, Json) {
        self.next_position += 1;
        let id = self.next_position;
        let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add((index as u64).wrapping_mul(1442695040888963407));
        let mut rnd = |range: i64| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((x >> 33) as i64) % range
        };
        let progress = index as f64;
        (
            id,
            json!({
                "id": id, "drive_id": drive_id, "car_id": 1,
                "date_ms": start_ms + index as i64 * 1000,
                "latitude": 52.0 + progress * 0.00031 + rnd(100) as f64 * 1e-6,
                "longitude": 0.1 + progress * 0.00047 + rnd(100) as f64 * 1e-6,
                "speed": 20 + rnd(90), "power": (rnd(600) - 100) as f64 * 0.37,
                "battery_level": 80 - (index / 60) as i64, "usable_battery_level": 79 - (index / 60) as i64,
                "elevation": 30 + rnd(40), "odometer": 12000.0 + progress * 0.0123,
                "ideal_battery_range_km": 350.0 - progress * 0.021, "est_battery_range_km": 310.0 - progress * 0.019,
                "rated_battery_range_km": 340.0 - progress * 0.02,
                "fan_status": rnd(3), "driver_temp_setting": 21.0, "passenger_temp_setting": 21.0,
                "is_climate_on": rnd(2) == 1, "inside_temp": 19.5 + rnd(30) as f64 * 0.1, "outside_temp": 8.0 + rnd(40) as f64 * 0.1,
                "tpms_pressure_fl": 2.9, "tpms_pressure_fr": 2.9, "tpms_pressure_rl": 3.0, "tpms_pressure_rr": 3.0,
            }),
        )
    }

    /// A closed drive and its positions; the drive row goes last or first
    /// by \`drive_last\`.
    fn drive(&mut self, positions: usize, start_ms: i64, labels: (&str, &str), drive_last: bool) -> (i64, Vec<SyncMutation>) {
        self.next_drive += 1;
        let id = self.next_drive;
        let drive = json!({
            "id": id, "car_id": 1, "start_date_ms": start_ms, "end_date_ms": start_ms + positions as i64 * 1000,
            "distance_km": positions as f64 * 0.0123, "duration_min": (positions / 60) as i64 + 1, "speed_max": 110,
            "outside_temp_avg": 8.4, "inside_temp_avg": 20.1, "power_max": 88.0, "power_min": -42.0,
            "start_ideal_range_km": 350.0, "end_ideal_range_km": 340.0, "start_rated_range_km": 340.0, "end_rated_range_km": 330.0,
            "start_address": labels.0, "end_address": labels.1, "start_latitude": 52.0, "start_longitude": 0.1,
            "end_latitude": 52.1, "end_longitude": 0.2, "ascent": 40, "descent": 35,
        });
        let mut out = Vec::new();
        if !drive_last {
            out.push(self.mutation("drive", id, drive.clone()));
        }
        for index in 0..positions {
            let (position_id, payload) = self.position(Some(id), index, start_ms, id as u64);
            out.push(self.mutation("position", position_id, payload));
        }
        if drive_last {
            out.push(self.mutation("drive", id, drive));
        }
        (id, out)
    }

    fn charge(&mut self, samples: usize, start_ms: i64, label: &str, closed: bool) -> (i64, Vec<SyncMutation>) {
        self.next_charge += 1;
        let id = self.next_charge;
        let charge = json!({
            "id": id, "car_id": 1, "start_date_ms": start_ms,
            "end_date_ms": if closed { Json::from(start_ms + samples as i64 * 60_000) } else { Json::Null },
            "charge_energy_added": 22.5, "charge_energy_used_kwh": 24.1, "start_ideal_range_km": 120.0, "end_ideal_range_km": 300.0,
            "cost": 4.2, "start_latitude": 52.0, "start_longitude": 0.1, "start_battery_level": 30, "end_battery_level": 80,
            "duration_min": samples as i64, "address": label, "location_name": label, "geofence": "Home", "outside_temp_avg": 7.5,
            "start_rated_range_km": 115.0, "end_rated_range_km": 290.0,
        });
        let mut out = vec![self.mutation("charge", id, charge)];
        for index in 0..samples {
            self.next_sample += 1;
            let sample_id = self.next_sample;
            let sample = json!({
                "id": sample_id, "charge_process_id": id, "timestamp_ms": start_ms + index as i64 * 60_000,
                "battery_level": 30 + index as i64, "usable_battery_level": 30 + index as i64, "charge_energy_added_kwh": index as f64 * 0.7,
                "charger_power_kw": 11.0, "charger_voltage": 230.0, "charger_actual_current": 16.0, "charger_pilot_current": 16.0,
                "charger_phases": 3, "ideal_range_km": 120.0 + index as f64, "rated_range_km": 115.0 + index as f64, "outside_temp_c": 7.0,
            });
            out.push(self.mutation("charge_sample", sample_id, sample));
        }
        (id, out)
    }

    fn state(&mut self, state: &str, start_ms: i64, end: Option<i64>) -> Vec<SyncMutation> {
        self.next_state += 1;
        let id = self.next_state;
        vec![self.mutation("state", id, json!({"id": id, "car_id": 1, "state": state, "start_date_ms": start_ms, "end_date_ms": end}))]
    }

    fn update(&mut self, start_ms: i64) -> Vec<SyncMutation> {
        self.next_update += 1;
        let id = self.next_update;
        vec![self.mutation("update", id, json!({"id": id, "car_id": 1, "start_date_ms": start_ms, "end_date_ms": start_ms + 3_600_000, "version": "2025.2"}))]
    }

    fn apply(&mut self, mutations: &[SyncMutation]) -> ApplyOutcome {
        self.store.apply_mutations(self.vehicle, mutations).unwrap()
    }

    fn step(&mut self) -> Box<PreparedLiveStep> {
        self.step_with(LiveStepLimits::default())
    }

    fn step_with(&mut self, limits: LiveStepLimits) -> Box<PreparedLiveStep> {
        let outcome = {
            let ctx = self.ctx(limits);
            self.store.prepare_step(self.vehicle, &ctx).unwrap()
        };
        match outcome {
            PrepareOutcome::Step(step) => step,
            PrepareOutcome::Nothing => panic!("nothing pending"),
            PrepareOutcome::NeedsRotation(reason) => panic!("needs rotation: {reason:?}"),
        }
    }
}

/// \`Path::leak\`-style helper: the context borrows the packs directory for the
/// call only, so tests keep it as a leaked static str path.
trait LeakPath {
    fn leak_path(self) -> &'static Path;
}
impl LeakPath for PathBuf {
    fn leak_path(self) -> &'static Path {
        Box::leak(self.into_boxed_path())
    }
}

fn schema_rows(connection: &Connection) -> BTreeMap<String, String> {
    let mut statement = connection
        .prepare("SELECT type||':'||name,sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY type,name")
        .unwrap();
    statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap().map(Result::unwrap).collect()
}

fn count(connection: &Connection, table: &str) -> u64 {
    connection.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get::<_, i64>(0)).unwrap() as u64
}

fn lines_hash(connection: &Connection, sql: &str, columns: usize) -> (u64, String) {
    let mut statement = connection.prepare(sql).unwrap();
    let mut rows = statement.query([]).unwrap();
    let mut hash = Sha256::new();
    let mut n = 0;
    while let Some(row) = rows.next().unwrap() {
        let parts: Vec<String> = (0..columns)
            .map(|i| match row.get_ref(i).unwrap() {
                rusqlite::types::ValueRef::Text(bytes) => String::from_utf8(bytes.to_vec()).unwrap(),
                rusqlite::types::ValueRef::Integer(v) => v.to_string(),
                _ => panic!("witness value type"),
            })
            .collect();
        hash.update(parts.join("\t").as_bytes());
        hash.update(b"\n");
        n += 1;
    }
    (n, hex::encode(hash.finalize()))
}

/// One pack of a step as the App reads it: the file and what the receipt says of it.
pub(crate) struct PackFile {
    pub path: PathBuf,
    pub sha256: String,
    pub uncompressed_bytes: u64,
    pub ordinal: u32,
}

/// What the App already holds when it verifies a live step.
pub(crate) struct AppExpectation<'a> {
    pub key: &'a CursorKey,
    pub target_raw_sha256: &'a str,
    pub selected_car_id: i64,
}

fn pack_files(step: &PreparedLiveStep) -> Vec<PackFile> {
    step.packs
        .iter()
        .map(|pack| PackFile {
            path: pack.path.clone(),
            sha256: pack.sha256.to_string(),
            uncompressed_bytes: pack.uncompressed_bytes,
            ordinal: pack.ordinal,
        })
        .collect()
}

fn unpack(packs: &[PackFile], dir: &Path) -> Vec<PathBuf> {
    packs
        .iter()
        .map(|pack| {
            let compressed = std::fs::read(&pack.path).unwrap();
            assert_eq!(hex::encode(Sha256::digest(&compressed)), pack.sha256);
            let decoded = zstd::stream::decode_all(&compressed[..]).unwrap();
            assert_eq!(decoded.len() as u64, pack.uncompressed_bytes);
            let path = dir.join(format!("part-{}.sqlite", pack.ordinal));
            std::fs::write(&path, decoded).unwrap();
            path
        })
        .collect()
}

/// The App's staging and verification of a changed set, plus the live rules.
/// Returns the stage connection so a caller can read the rows.
fn verify_like_app(step: &PreparedLiveStep, fx: &Fx) -> Result<(tempfile::TempDir, Vec<PathBuf>), String> {
    let expect = AppExpectation {
        key: &fx.key,
        target_raw_sha256: &fx.head.target_raw_sha256,
        selected_car_id: fx.binding.selected_car_id,
    };
    verify_receipt_like_app(&step.receipt_json, &pack_files(step), &expect)
}

/// The App's staging and verification of a receipt and its packs; also run by
/// the end-to-end live wire test on what the Hub serves.
pub(crate) fn verify_receipt_like_app(
    receipt_json: &[u8],
    packs: &[PackFile],
    expect: &AppExpectation<'_>,
) -> Result<(tempfile::TempDir, Vec<PathBuf>), String> {
    let work = tempfile::tempdir().unwrap();
    let receipt: Json = serde_json::from_slice(receipt_json).map_err(|e| e.to_string())?;
    if !ManifestSigning::from_cursor_key(expect.key).verifies_control_document(receipt_json) {
        return Err("receipt signature".into());
    }
    // 1.5 receipt rules.
    if receipt["target"] != receipt["base"] {
        return Err("live target is not the base head".into());
    }
    let (from, to) = (receipt["from_live_sequence"].as_u64().unwrap(), receipt["to_live_sequence"].as_u64().unwrap());
    if to != from + 1 || receipt["live_sequence"].as_u64() != Some(to) {
        return Err("live sequence members".into());
    }
    if receipt["target_raw_sha256"] != json!(expect.target_raw_sha256) {
        return Err("target_raw_sha256 is not the head's commitment".into());
    }
    let paths = unpack(packs, work.path());
    if paths.len() != receipt["chunks"].as_array().unwrap().len() {
        return Err("delta pack count mismatch".into());
    }
    let expected = Connection::open_in_memory().unwrap();
    expected.execute_batch(DELTA_SQL).unwrap();
    let expected_schema = schema_rows(&expected);
    let (base, target) = (&receipt["base"], &receipt["target"]);
    let source = &receipt["source"];
    let text = |v: &Json| v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string());
    let expected_meta: BTreeMap<String, String> = [
        ("payload_format", "teslatlas-physical-v3-delta-v1".to_owned()),
        ("base_manifest_id", text(&base["manifest_id"])),
        ("base_receipt_id", text(&base["receipt_id"])),
        ("base_manifest_sha256", text(&base["manifest_sha256"])),
        ("base_sequence", text(&base["sequence"])),
        ("target_manifest_id", text(&target["manifest_id"])),
        ("target_receipt_id", text(&target["receipt_id"])),
        ("target_manifest_sha256", text(&target["manifest_sha256"])),
        ("target_sequence", text(&target["sequence"])),
        ("target_raw_sha256", text(&receipt["target_raw_sha256"])),
        ("installation_id", text(&source["installation_id"])),
        ("account_id", text(&source["account_id"])),
        ("vehicle_id", text(&source["vehicle_id"])),
        ("generation", text(&source["generation"])),
        ("selected_car_id", text(&source["selected_car_id"])),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let stage_path = work.path().join("stage.sqlite");
    let stage = Connection::open(&stage_path).unwrap();
    stage.execute_batch(DELTA_SQL).unwrap();
    let mut total_decoded = 0_u64;
    for (index, path) in paths.iter().enumerate() {
        total_decoded += std::fs::metadata(path).unwrap().len();
        let pack = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let integrity: String = pack.query_row("PRAGMA quick_check", [], |r| r.get(0)).unwrap();
        if integrity != "ok" || schema_rows(&pack) != expected_schema {
            return Err("delta pack schema or integrity is invalid".into());
        }
        let meta: BTreeMap<String, String> = pack
            .prepare("SELECT key,value FROM delta_metadata ORDER BY key")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        if meta != expected_meta {
            return Err("physical pack binding mismatch".into());
        }
        drop(pack);
        stage.execute("ATTACH DATABASE ?1 AS part", [format!("file:{}?mode=ro&immutable=1", path.display())]).unwrap();
        for name in RAW.iter().chain(EVIDENCE.iter()) {
            stage.execute(&format!("INSERT INTO main.{name} SELECT * FROM part.{name}"), []).map_err(|e| e.to_string())?;
        }
        if index == 0 {
            stage.execute("INSERT INTO main.delta_metadata SELECT * FROM part.delta_metadata", []).unwrap();
        }
        stage.execute_batch("DETACH DATABASE part").unwrap();
    }
    if total_decoded != receipt["total_uncompressed_bytes"].as_u64().unwrap() {
        return Err("delta decoded total mismatch".into());
    }
    let raw_rows: u64 = RAW.iter().map(|t| count(&stage, t)).sum();
    if raw_rows != count(&stage, "row_roles") || raw_rows + count(&stage, "tombstones") != receipt["total_rows"].as_u64().unwrap() {
        return Err("delta typed row roles/count are incomplete".into());
    }
    for table in RAW {
        let missing: bool = stage
            .query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} r WHERE NOT EXISTS(SELECT 1 FROM row_roles rr WHERE rr.table_name='{table}' AND rr.entity_id=r.id))"),
                [],
                |r| r.get(0),
            )
            .unwrap();
        if missing {
            return Err("delta typed row role is missing".into());
        }
    }
    let overlap: bool = stage
        .query_row("SELECT EXISTS(SELECT 1 FROM row_roles r JOIN tombstones t ON t.table_name=r.table_name AND t.entity_id=r.entity_id)", [], |r| r.get(0))
        .unwrap();
    if overlap {
        return Err("delta upsert overlaps tombstone".into());
    }
    let (wc, wh) = lines_hash(&stage, "SELECT table_name,entity_id,effect FROM affected_projected_ids ORDER BY table_name,entity_id", 3);
    let (rc, rh) = lines_hash(&stage, "SELECT root_type,root_id,base_state,target_state,target_child_count FROM impacted_roots ORDER BY root_type,root_id", 5);
    if wc != receipt["affected_projected_ids_count"].as_u64().unwrap()
        || wh != receipt["affected_projected_ids_sha256"].as_str().unwrap()
        || rc != receipt["impacted_roots_count"].as_u64().unwrap()
        || rh != receipt["impacted_roots_sha256"].as_str().unwrap()
    {
        return Err("delta signed witness hash or count mismatch".into());
    }
    verify_closure(&stage)?;
    verify_scope_and_values(&stage, expect.selected_car_id)?;
    // 1.5 live pack rules.
    if count(&stage, "tombstones") != 0 {
        return Err("live changed set deletes rows".into());
    }
    let open: i64 = stage.query_row("SELECT COUNT(*) FROM impacted_roots WHERE target_state <> 'closed'", [], |r| r.get(0)).unwrap();
    if open != 0 {
        return Err("live changed set publishes an open or absent root".into());
    }
    drop(stage);
    Ok((work, paths))
}

fn verify_closure(c: &Connection) -> Result<(), String> {
    let mut roots = c.prepare("SELECT root_type,root_id,base_state,target_state,target_child_count FROM impacted_roots").unwrap();
    let mut rows = roots.query([]).unwrap();
    while let Some(row) = rows.next().unwrap() {
        let kind: String = row.get(0).unwrap();
        let id: i64 = row.get(1).unwrap();
        let target: String = row.get(3).unwrap();
        let expected_children: i64 = row.get(4).unwrap();
        let (root_table, child_table, child_key, projected_root) = if kind == "drive" {
            ("drives", "positions", "drive_id", "drives")
        } else {
            ("charging_processes", "charges", "charging_process_id", "charges")
        };
        let actual: i64 = c.query_row(&format!("SELECT COUNT(*) FROM {child_table} WHERE {child_key}=?1"), [id], |r| r.get(0)).unwrap();
        if actual != expected_children {
            return Err("incomplete impacted root".into());
        }
        let end: Option<Option<i64>> = c.query_row(&format!("SELECT end_date_pg_us FROM {root_table} WHERE id=?1"), [id], |r| r.get(0)).optional().unwrap();
        if (target == "absent") != end.is_none() || (target == "open") != end.is_some_and(|e| e.is_none()) || (target == "closed") != end.is_some_and(|e| e.is_some()) {
            return Err("impacted root state does not match typed target".into());
        }
        let effect: Option<String> = c
            .query_row("SELECT effect FROM affected_projected_ids WHERE table_name=?1 AND entity_id=?2", params![projected_root, id], |r| r.get(0))
            .optional()
            .unwrap();
        let base: String = row.get(2).unwrap();
        if !(target == "absent" && base == "absent") && effect.as_deref() != Some(if target == "absent" { "delete" } else { "recompute" }) {
            return Err("impacted root is outside signed projection scope".into());
        }
    }
    let orphan: bool = c
        .query_row("SELECT EXISTS(SELECT 1 FROM charges c LEFT JOIN charging_processes p ON p.id=c.charging_process_id WHERE p.id IS NULL)", [], |r| r.get(0))
        .unwrap();
    if orphan {
        return Err("charge sample has no required process parent".into());
    }
    Ok(())
}

fn verify_scope_and_values(c: &Connection, selected_car_id: i64) -> Result<(), String> {
    for (raw, projected) in [
        ("cars", "cars"),
        ("car_settings", "car_settings"),
        ("drives", "drives"),
        ("positions", "positions"),
        ("charging_processes", "charges"),
        ("charges", "charge_samples"),
        ("states", "car_states"),
        ("updates", "car_updates"),
    ] {
        let missing: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM row_roles r WHERE r.table_name=?1 AND r.role='changed' AND NOT EXISTS(SELECT 1 FROM affected_projected_ids a WHERE a.table_name=?2 AND a.entity_id=r.entity_id AND a.effect='recompute'))",
                params![raw, projected],
                |r| r.get(0),
            )
            .unwrap();
        if missing {
            return Err(format!("direct operation escapes signed scope: {raw}"));
        }
    }
    for (root, kind, child, fk, projected) in [
        ("drives", "drive", "positions", "drive_id", "positions"),
        ("charging_processes", "charge", "charges", "charging_process_id", "charge_samples"),
    ] {
        let missing: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM row_roles r WHERE r.table_name=?1 AND r.role='changed' AND NOT EXISTS(SELECT 1 FROM impacted_roots i WHERE i.root_type=?2 AND i.root_id=r.entity_id))",
                params![root, kind],
                |r| r.get(0),
            )
            .unwrap();
        if missing {
            return Err(format!("changed root row is not an impacted root: {root}"));
        }
        let child_missing: bool = c
            .query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {child} r JOIN row_roles rr ON rr.table_name=?1 AND rr.entity_id=r.id WHERE rr.role='changed' AND r.{fk} IS NOT NULL AND NOT EXISTS(SELECT 1 FROM impacted_roots i WHERE i.root_type=?2 AND i.root_id=r.{fk})) OR EXISTS(SELECT 1 FROM {child} r JOIN impacted_roots i ON i.root_type=?2 AND i.root_id=r.{fk} WHERE NOT EXISTS(SELECT 1 FROM affected_projected_ids a WHERE a.table_name=?3 AND a.entity_id=r.id AND a.effect='recompute'))"),
                params![child, kind, projected],
                |r| r.get(0),
            )
            .unwrap();
        if child_missing {
            return Err(format!("closure: child of {root}"));
        }
    }
    for table in RAW {
        let columns: Vec<(String, String)> = c
            .prepare(&format!("PRAGMA table_info({table})"))
            .unwrap()
            .query_map([], |r| Ok((r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for (name, kind) in columns {
            let predicate = if kind == "BLOB" {
                Some(format!("{name} IS NOT NULL AND length({name})!=8"))
            } else {
                name.strip_suffix("_is_nan").map(|value| format!("{name} NOT IN(0,1) OR ({name}=1 AND {value} IS NOT NULL)"))
            };
            if let Some(p) = predicate {
                let bad: bool = c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {p})"), [], |r| r.get(0)).unwrap();
                if bad {
                    return Err("physical value representation mismatch".into());
                }
            }
        }
        if ["cars", "drives", "positions", "charging_processes", "states", "updates"].contains(&table) {
            let key = if table == "cars" { "id" } else { "car_id" };
            let escaped: bool = c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {key}!=?1)"), [selected_car_id], |r| r.get(0)).unwrap();
            if escaped {
                return Err("source mismatch".into());
            }
        }
    }
    Ok(())
}

/// The App mirror: head rows plus every changed row of every applied step.
struct Mirror(BTreeMap<(&'static str, i64), LiveRow>);

impl Mirror {
    fn new(seed: &HeadSeed) -> Self {
        Self(seed.rows.iter().map(|row| ((row.table, row.id), row.clone())).collect())
    }

    fn apply(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let pack = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            let roles: BTreeSet<(String, i64)> = pack
                .prepare("SELECT table_name,entity_id FROM row_roles WHERE role='changed'")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            for table in PHYSICAL_TABLES_2_2 {
                for row in read_table(&pack, table).unwrap() {
                    if roles.contains(&(table.to_owned(), row.id)) {
                        self.0.insert((table, row.id), row);
                    }
                }
            }
        }
    }

    fn digests(&self) -> BTreeMap<(&'static str, i64), [u8; 32]> {
        self.0.iter().map(|(key, row)| (*key, row.digest())).collect()
    }
}

/// Compares two row sets and names the first differences instead of dumping both.
fn assert_same(label: &str, left: &BTreeMap<(&'static str, i64), [u8; 32]>, right: &BTreeMap<(&'static str, i64), [u8; 32]>) {
    let only_left: Vec<_> = left.keys().filter(|k| !right.contains_key(*k)).take(5).collect();
    let only_right: Vec<_> = right.keys().filter(|k| !left.contains_key(*k)).take(5).collect();
    let differ: Vec<_> = left.iter().filter(|(k, v)| right.get(*k).is_some_and(|other| other != *v)).map(|(k, _)| k).take(5).collect();
    assert!(
        only_left.is_empty() && only_right.is_empty() && differ.is_empty(),
        "{label}: only in left {only_left:?} ({}), only in right {only_right:?} ({}), differing {differ:?}",
        left.len(),
        right.len()
    );
}

fn store_digests(store: &LiveStore, vehicle: Uuid) -> BTreeMap<(&'static str, i64), [u8; 32]> {
    store.rows(vehicle, false).unwrap().into_iter().map(|row| ((row.table, row.id), row.digest())).collect()
}

const T0: i64 = 1_765_000_000_000;

#[test]
fn an_appended_drive_with_positions_is_one_small_changed_set_the_app_accepts() {
    let mut fx = Fx::new();
    let (_, mutations) = fx.drive(3_000, T0, ("Home, 1 High Street", "Work, Station Road"), true);
    assert!(matches!(fx.apply(&mutations), ApplyOutcome::Applied { upserted, .. } if upserted == 3_001));
    let summary = fx.store.pending_summary(fx.vehicle).unwrap();
    assert_eq!((summary.drives, summary.charges, summary.rows), (1, 0, 3_001));
    let mut step = fx.step();
    assert_eq!((step.from_live, step.to_live), (0, 1));
    assert!(step.total_compressed_bytes < 300_000, "one changed set is {} bytes", step.total_compressed_bytes);
    assert_eq!(step.impacted_roots, 1);
    verify_like_app(&step, &fx).expect("the App's verifier accepts the live step");
    fx.store.commit_step(&mut step, 1_000).unwrap();
    let head = fx.store.head(fx.vehicle).unwrap().unwrap();
    assert_eq!((head.live_position, head.high_water), (1, 1));
    assert_eq!(fx.store.pending_summary(fx.vehicle).unwrap().rows, 0);
    // The drive row references the seeded addresses, not new ones.
    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    assert!(!rows.iter().any(|row| row.table == "addresses"));
    eprintln!("3,000 positions: {} compressed bytes, {} decoded", step.total_compressed_bytes, step.packs.iter().map(|p| p.uncompressed_bytes).sum::<u64>());
}

#[test]
fn live_step_receipt_has_exactly_the_keys_of_the_1_5_schema() {
    let mut fx = Fx::new();
    let (_, mutations) = fx.drive(5, T0, ("Home, 1 High Street", "Work, Station Road"), false);
    fx.apply(&mutations);
    let step = fx.step();
    let receipt: Json = serde_json::from_slice(&step.receipt_json).unwrap();
    let schema: Json =
        serde_json::from_str(include_str!("../../../protocol/profiles/hub-sync-v1/1.5.0/physical-changed-set-receipt.schema.json")).unwrap();
    let definition = &schema["$defs"]["receipt"];
    let properties: BTreeSet<&str> = definition["properties"].as_object().unwrap().keys().map(String::as_str).collect();
    let keys: BTreeSet<&str> = receipt.as_object().unwrap().keys().map(String::as_str).collect();
    assert!(keys.is_subset(&properties), "unknown receipt keys: {:?}", keys.difference(&properties).collect::<Vec<_>>());
    for required in definition["required"].as_array().unwrap() {
        assert!(keys.contains(required.as_str().unwrap()), "missing {required}");
    }
    verify_like_app(&step, &fx).unwrap();
}

#[test]
fn fifty_steps_then_a_fold_equal_a_fresh_full_publication() {
    let mut fx = Fx::new();
    let mut mirror = Mirror::new(&fx.seed);
    let mut first_drive_position = None;
    for i in 0..50_i64 {
        let start = T0 + i * 7_200_000;
        let mutations = match i % 5 {
            0 => {
                let (_, m) = fx.drive(20, start, ("Home, 1 High Street", if i % 10 == 0 { "Work, Station Road" } else { "New Place" }), i % 2 == 0);
                if first_drive_position.is_none() {
                    first_drive_position = Some(fx.next_position);
                }
                m
            }
            1 => fx.charge(6, start, if i % 2 == 0 { "Home, 1 High Street" } else { "Fast Charger A" }, true).1,
            2 => fx.state(if i % 4 == 0 { "online" } else { "asleep" }, start, Some(start + 600_000)),
            3 => fx.drive(8, start, ("Shop, Market Square", "Home, 1 High Street"), true).1,
            _ => {
                if i == 24 {
                    let mut m = fx.update(start);
                    m.push(fx.mutation("car", 1, json!({"id": 1, "name": "Renamed car", "model": "3", "vin": "5YJ3E1EA7KF000000"})));
                    m
                } else if i == 49 {
                    // A terrain-style edit of one position of an earlier live drive.
                    let id = first_drive_position.unwrap();
                    let (_, mut payload) = fx.position(Some(2_001), 0, T0, 2_001);
                    payload["id"] = json!(id);
                    payload["elevation"] = json!(77);
                    vec![fx.mutation("position", id, payload)]
                } else {
                    fx.update(start)
                }
            }
        };
        assert!(matches!(fx.apply(&mutations), ApplyOutcome::Applied { .. }), "step {i}");
        let mut step = fx.step();
        assert_eq!(step.to_live, (i + 1) as u64, "one step per publication");
        let (work, paths) = verify_like_app(&step, &fx).unwrap_or_else(|error| panic!("step {i}: {error}"));
        mirror.apply(&paths);
        drop(work);
        fx.store.commit_step(&mut step, 10_000 + i).unwrap();
    }
    assert_eq!(fx.store.head(fx.vehicle).unwrap().unwrap().live_position, 50);
    let overlay = store_digests(&fx.store, fx.vehicle);
    // App mirror after 50 steps equals the overlay's rows...
    assert_same("mirror vs overlay", &mirror.digests(), &overlay);
    // ...and both equal a fresh publication: every mutation converted in one pass.
    let mut fresh = LiveStore::open(&fx.dir.path().join("fresh.sqlite")).unwrap();
    fresh.activate_head(fx.vehicle, &fx.head, &fx.seed, 0).unwrap();
    let all = fx.all.clone();
    assert!(matches!(fresh.apply_mutations(fx.vehicle, &all).unwrap(), ApplyOutcome::Applied { .. }));
    assert_same("fresh vs overlay", &store_digests(&fresh, fx.vehicle), &overlay);
    // The new addresses were allocated above the head's id space.
    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    let new_addresses: Vec<i64> = rows.iter().filter(|r| r.table == "addresses").map(|r| r.id).collect();
    assert_eq!(new_addresses, vec![4, 5]);
    // Every live charge got a stationary position in the reserved range.
    assert!(rows.iter().filter(|r| r.table == "charging_processes").all(|r| r.int("position_id").unwrap() >= SYNTH_POSITION_ID_BASE));
}

#[test]
fn the_journal_and_the_cursor_survive_a_restart() {
    let mut fx = Fx::new();
    let mut kept = Vec::new();
    for i in 0..3 {
        let (_, m) = fx.drive(10, T0 + i * 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true);
        fx.apply(&m);
        let mut step = fx.step();
        fx.store.commit_step(&mut step, 500 + i).unwrap();
        kept.push((step.to_live, step.receipt_json.clone()));
    }
    let path = fx.dir.path().join("live.sqlite");
    let before = store_digests(&fx.store, fx.vehicle);
    fx.store = LiveStore::open(&path).unwrap();
    let head = fx.store.head(fx.vehicle).unwrap().unwrap();
    assert_eq!((head.live_position, head.high_water, head.applied_revision), (3, 3, fx.revision));
    for (sequence, receipt) in kept {
        let entry = fx.store.journal_entry(fx.vehicle, &fx.head.receipt_id, sequence).unwrap().expect("journal row");
        assert_eq!(entry.receipt_json, receipt);
        assert!(entry.packs.iter().all(|pack| fx.packs().join("sha256").join(format!("{}.sqlite.zst", pack.sha256)).exists()));
    }
    assert_same("restart", &store_digests(&fx.store, fx.vehicle), &before);
    // Replay of an applied revision is skipped; the next step continues at 4.
    let replayed = fx.all.clone();
    assert!(matches!(fx.apply(&replayed), ApplyOutcome::Applied { upserted: 0, .. }));
    let (_, m) = fx.drive(10, T0 + 99 * 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true);
    fx.apply(&m);
    let step = fx.step();
    assert_eq!((step.from_live, step.to_live), (3, 4));
}

#[test]
fn a_step_interrupted_before_commit_replays_to_identical_content() {
    let mut fx = Fx::new();
    let (_, m) = fx.drive(40, T0, ("Home, 1 High Street", "Fast Charger A"), true);
    fx.apply(&m);
    let (receipt, digests) = {
        let first = fx.step();
        (first.receipt_json.clone(), first.packs.iter().map(|p| p.sha256).collect::<Vec<_>>())
        // dropped without commit: the packs it created are removed
    };
    for digest in &digests {
        assert!(!fx.packs().join("sha256").join(format!("{digest}.sqlite.zst")).exists(), "uncommitted pack removed");
    }
    let mut second = fx.step();
    assert_eq!(second.receipt_json, receipt, "same pending rows, same signed step");
    assert_eq!(second.packs.iter().map(|p| p.sha256).collect::<Vec<_>>(), digests);
    fx.store.commit_step(&mut second, 1).unwrap();
    // Committing the same step again is a replay, not a second step.
    fx.store.commit_step(&mut second, 2).unwrap();
    assert_eq!(fx.store.head(fx.vehicle).unwrap().unwrap().live_position, 1);
    // A different content for a signed position is refused.
    let (_, m) = fx.drive(4, T0 + 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true);
    fx.apply(&m);
    let mut forged = fx.step();
    forged.from_live = 0;
    forged.to_live = 1;
    assert!(matches!(fx.store.commit_step(&mut forged, 3), Err(LiveStoreError::Conflict(_))));
}

#[test]
fn the_fold_bound_triggers_a_rotation_that_keeps_the_ledger() {
    let mut fx = Fx::new();
    let bound = FoldBound { max_steps: 3, max_journal_bytes: u64::MAX, max_live_rows: u64::MAX };
    for i in 0..3 {
        assert_eq!(fx.store.fold_due(fx.vehicle, &bound).unwrap(), None);
        let (_, m) = fx.drive(10, T0 + i * 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true);
        fx.apply(&m);
        let mut step = fx.step();
        fx.store.commit_step(&mut step, i).unwrap();
    }
    assert_eq!(fx.store.fold_due(fx.vehicle, &bound).unwrap(), Some(FoldReason::Steps));
    let by_bytes = FoldBound { max_steps: u64::MAX, max_journal_bytes: 1, max_live_rows: u64::MAX };
    assert_eq!(fx.store.fold_due(fx.vehicle, &by_bytes).unwrap(), Some(FoldReason::JournalBytes));
    let by_rows = FoldBound { max_steps: u64::MAX, max_journal_bytes: u64::MAX, max_live_rows: 5 };
    assert_eq!(fx.store.fold_due(fx.vehicle, &by_rows).unwrap(), Some(FoldReason::LiveRows));
    // The fold: the new head's seed carries every row the overlay holds.
    let folded = fx.store.rows(fx.vehicle, false).unwrap();
    let next = head_identity(2);
    let seed = HeadSeed::from_rows(folded.clone(), fx.seed.max_ids.clone());
    assert!(fx.store.rotate_head(fx.vehicle, &head_identity(1), &seed, fx.revision, 9).is_err(), "rotating to the active head is refused");
    fx.store.rotate_head(fx.vehicle, &next, &seed, fx.revision, 9).unwrap();
    let head = fx.store.head(fx.vehicle).unwrap().unwrap();
    assert_eq!((head.identity.receipt_id.as_str(), head.live_position, head.high_water), ("receipt-2", 0, 0));
    assert_eq!(fx.store.fold_due(fx.vehicle, &bound).unwrap(), None);
    let (old, position, high_water) = fx.store.ledger_entry(fx.vehicle, "receipt-1").unwrap().expect("old head recorded");
    assert_eq!((old.manifest_id.as_str(), position, high_water), ("manifest-1", 3, 3));
    assert!(fx.store.journal_entry(fx.vehicle, "receipt-1", 1).unwrap().is_none());
    // The folded rows are all there; nothing is pending any more.
    assert_eq!(fx.store.rows(fx.vehicle, false).unwrap().len(), folded.len());
    assert_eq!(fx.store.pending_summary(fx.vehicle).unwrap().rows, 0);
    fx.head = next;
}

#[test]
fn changes_the_overlay_cannot_publish_ask_for_a_rotation_and_store_nothing() {
    let mut fx = Fx::new();
    let before = store_digests(&fx.store, fx.vehicle);
    let mut tomb = fx.mutation("drive", 2_500, json!({}));
    tomb.operation = "tombstone".into();
    assert_eq!(fx.apply(&[tomb]), ApplyOutcome::NeedsRotation(RotationReason::Tombstone));
    // A drive the head already holds (id inside the head's id space). Each
    // refused batch leaves the cursor where it was, so each starts at 1.
    fx.revision = 0;
    let edit = fx.mutation("drive", 5, json!({"id": 5, "car_id": 1, "start_date_ms": T0, "end_date_ms": T0 + 1000}));
    assert_eq!(fx.apply(&[edit]), ApplyOutcome::NeedsRotation(RotationReason::HeadRootEdit));
    fx.revision = 0;
    let geofence = fx.mutation("geofence", 9, json!({}));
    assert_eq!(fx.apply(&[geofence]), ApplyOutcome::NeedsRotation(RotationReason::UnsupportedEntity));
    fx.revision = 0;
    let orphan = fx.mutation("position", 1_100_500, json!({"id": 1_100_500, "drive_id": 7_777, "car_id": 1, "date_ms": T0, "latitude": 1.0, "longitude": 2.0}));
    assert_eq!(fx.apply(&[orphan]), ApplyOutcome::NeedsRotation(RotationReason::OrphanChild));
    assert_same("nothing stored", &store_digests(&fx.store, fx.vehicle), &before);
    assert_eq!(fx.store.head(fx.vehicle).unwrap().unwrap().applied_revision, 0, "the cursor did not move");
    assert!(matches!(
        fx.store.apply_mutations(fx.vehicle, &[SyncMutation { revision: 9, ..fx.all[0].clone() }]),
        Err(LiveStoreError::Gap { expected: 1, found: 9 })
    ));
}

#[test]
fn an_over_limit_publication_is_split_into_consecutive_closed_steps() {
    let mut fx = Fx::new();
    let mut mutations = Vec::new();
    for i in 0..5 {
        mutations.extend(fx.drive(12, T0 + i * 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true).1);
    }
    fx.apply(&mutations);
    let limits = LiveStepLimits { max_roots: 2, ..LiveStepLimits::default() };
    let mut mirror = Mirror::new(&fx.seed);
    let mut sizes = Vec::new();
    for expected in 1..=3_u64 {
        let mut step = fx.step_with(limits);
        assert_eq!(step.to_live, expected);
        sizes.push(step.impacted_roots);
        let (work, paths) = verify_like_app(&step, &fx).unwrap();
        mirror.apply(&paths);
        drop(work);
        fx.store.commit_step(&mut step, expected as i64).unwrap();
    }
    assert_eq!(sizes, vec![2, 2, 1]);
    assert_eq!(fx.store.pending_summary(fx.vehicle).unwrap().rows, 0);
    assert_same("mirror vs store", &mirror.digests(), &store_digests(&fx.store, fx.vehicle));
    let outcome = {
        let ctx = fx.ctx(limits);
        fx.store.prepare_step(fx.vehicle, &ctx).unwrap()
    };
    assert!(matches!(outcome, PrepareOutcome::Nothing));
}

#[test]
fn one_root_larger_than_a_step_asks_for_a_rotation() {
    let mut fx = Fx::new();
    let (_, m) = fx.drive(30, T0, ("Home, 1 High Street", "Work, Station Road"), true);
    fx.apply(&m);
    let limits = LiveStepLimits { max_rows: 10, ..LiveStepLimits::default() };
    let outcome = {
        let ctx = fx.ctx(limits);
        fx.store.prepare_step(fx.vehicle, &ctx).unwrap()
    };
    assert!(matches!(outcome, PrepareOutcome::NeedsRotation(RotationReason::RootTooLarge)));
}

#[test]
fn the_overlay_state_tells_the_scheduler_when_to_fold() {
    use crate::runtime::history_rebuild::{FoldCause, OverlayState};
    let mut fx = Fx::new();
    let bound = FoldBound { max_steps: 2, ..FoldBound::default() };
    assert_eq!(fx.store.overlay_state(Uuid::from_u128(99), &bound).unwrap(), OverlayState::Unavailable);
    assert_eq!(fx.store.overlay_state(fx.vehicle, &bound).unwrap(), OverlayState::Serving);
    for i in 0..2 {
        let (_, m) = fx.drive(5, T0 + i * 3_600_000, ("Home, 1 High Street", "Work, Station Road"), true);
        fx.apply(&m);
        assert_eq!(fx.store.overlay_state(fx.vehicle, &bound).unwrap(), OverlayState::Serving, "appends are served");
        let mut step = fx.step();
        fx.store.commit_step(&mut step, i).unwrap();
    }
    assert_eq!(fx.store.overlay_state(fx.vehicle, &bound).unwrap(), OverlayState::FoldRequired(FoldCause::JournalBound));
    // A change a step cannot carry is remembered across a restart.
    let mut fresh = Fx::new();
    let mut tomb = fresh.mutation("drive", 2_500, json!({}));
    tomb.operation = "tombstone".into();
    assert_eq!(fresh.apply(&[tomb]), ApplyOutcome::NeedsRotation(RotationReason::Tombstone));
    fresh.store = LiveStore::open(&fresh.dir.path().join("live.sqlite")).unwrap();
    assert_eq!(fresh.store.rotation_requested(fresh.vehicle).unwrap().map(|pending| pending.stored).as_deref(), Some("tombstone"));
    assert_eq!(
        fresh.store.overlay_state(fresh.vehicle, &FoldBound::default()).unwrap(),
        OverlayState::FoldRequired(FoldCause::UnpublishableChange)
    );
    // Rotating to a new head clears it.
    let seed = HeadSeed::from_rows(fresh.store.rows(fresh.vehicle, false).unwrap(), fresh.seed.max_ids.clone());
    fresh.store.rotate_head(fresh.vehicle, &head_identity(2), &seed, 0, 1).unwrap();
    assert_eq!(fresh.store.overlay_state(fresh.vehicle, &FoldBound::default()).unwrap(), OverlayState::Serving);
}

#[test]
fn an_open_charge_is_not_published_until_it_closes() {
    let mut fx = Fx::new();
    let (id, m) = fx.charge(0, T0, "Home, 1 High Street", false);
    fx.apply(&m);
    assert_eq!(fx.store.pending_summary(fx.vehicle).unwrap().rows, 0);
    // The closing mutation brings the row; the stationary position is created once.
    fx.revision += 0;
    let closed = fx.mutation(
        "charge",
        id,
        json!({"id": id, "car_id": 1, "start_date_ms": T0, "end_date_ms": T0 + 3_600_000, "start_latitude": 52.0, "start_longitude": 0.1,
               "address": "Home, 1 High Street", "start_battery_level": 40, "end_battery_level": 80}),
    );
    fx.apply(std::slice::from_ref(&closed));
    let mut step = fx.step();
    verify_like_app(&step, &fx).unwrap();
    fx.store.commit_step(&mut step, 1).unwrap();
    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    assert_eq!(rows.iter().filter(|r| r.table == "positions").count(), 1);
    // Closing it again with a changed value keeps the same position id and publishes the root again, base 'closed'.
    let again = fx.mutation(
        "charge",
        id,
        json!({"id": id, "car_id": 1, "start_date_ms": T0, "end_date_ms": T0 + 3_600_000, "start_latitude": 52.0, "start_longitude": 0.1,
               "address": "Home, 1 High Street", "start_battery_level": 40, "end_battery_level": 81}),
    );
    fx.apply(&[again]);
    let mut second = fx.step();
    let (work, _) = verify_like_app(&second, &fx).unwrap();
    let stage = Connection::open(work.path().join("part-0.sqlite")).unwrap();
    let base: String = stage.query_row("SELECT base_state FROM impacted_roots", [], |r| r.get(0)).unwrap();
    assert_eq!(base, "closed");
    fx.store.commit_step(&mut second, 2).unwrap();
    assert_eq!(fx.store.rows(fx.vehicle, true).unwrap().iter().filter(|r| r.table == "positions").count(), 1);
}

#[test]
fn a_drive_with_a_stationary_endpoint_shared_with_an_open_charge_folds() {
    use crate::{
        hub_pack::ProjectionFixedNumericV2_2,
        source_db_reader::LiveSessionRows,
        sync::physical_fragments::tests::{physical_charging_process, physical_drive, physical_position},
    };
    for endpoint_returned_with_charge in [false, true] {
        let mut fx = Fx::new();
        let (drive_id, mut mutations) = fx.drive(0, T0, ("Start", "End"), true);
        let (charge_id, charge) = fx.charge(0, T0 + 1_000, "End", false);
        mutations.extend(charge);
        let parked = 1_100_123_i32;
        let mut drive = physical_drive();
        drive.id = drive_id as i32;
        drive.start_position_id = None;
        drive.end_position_id = Some(parked);
        let mut process = physical_charging_process(charge_id as i32, ProjectionFixedNumericV2_2::Finite(420));
        process.position_id = parked;
        process.end_date_pg_us = None;
        let mut position = physical_position();
        position.id = parked;
        position.drive_id = None;
        let sessions = LiveSessionRows {
            drives: vec![drive],
            positions: if endpoint_returned_with_charge { vec![position] } else { vec![] },
            charging_processes: vec![process],
            ..LiveSessionRows::default()
        };
        let exact = super::store::exact_rows_by_key(super::convert::exact_session_rows(&sessions).unwrap());
        let before = store_digests(&fx.store, fx.vehicle);
        for attempt in 0..2 {
            assert_eq!(
                fx.store.apply_mutations_exact(fx.vehicle, &mutations, &exact).unwrap(),
                ApplyOutcome::NeedsRotation(RotationReason::OrphanChild),
                "attempt {attempt}, position returned: {endpoint_returned_with_charge}"
            );
            assert_same("no partial publication", &store_digests(&fx.store, fx.vehicle), &before);
            assert_eq!(fx.store.pending_summary(fx.vehicle).unwrap().rows, 0);
            fx.store = LiveStore::open(&fx.dir.path().join("live.sqlite")).unwrap();
            assert_eq!(fx.store.rotation_requested(fx.vehicle).unwrap().unwrap().reason, Some(RotationReason::OrphanChild));
        }
    }
}

#[test]
fn physical_rows_carry_exact_representations() {
    let mut fx = Fx::new();
    let (_, m) = fx.drive(3, T0, ("Home, 1 High Street", "Work, Station Road"), true);
    fx.apply(&m);
    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    let drive = rows.iter().find(|r| r.table == "drives").unwrap();
    assert_eq!(drive.int("start_date_pg_us"), Some(T0 * 1_000 - 946_684_800_000_000));
    assert_eq!(drive.int("start_address_id"), Some(1));
    assert_eq!(drive.int("end_address_id"), Some(2));
    assert_eq!(drive.int("outside_temp_avg_e1"), Some(84));
    assert_eq!(drive.int("power_max"), Some(88));
    assert_eq!(drive.column("distance_f64_be"), Some(&LiveValue::Blob((3.0_f64 * 0.0123).to_bits().to_be_bytes().to_vec())));
    let first = rows.iter().filter(|r| r.table == "positions").map(|r| r.id).min().unwrap();
    assert_eq!(drive.int("start_position_id"), Some(first));
    assert!(rows.iter().filter(|r| r.table == "positions").all(|r| r.int("latitude_e6_is_nan") == Some(0)));
}

/// Review H-3: with the recorder's exact rows, a live charge is stored as the
/// recorder holds it: its own position (real id, microsecond timestamp, every
/// column) and its address, no synthetic stationary position and no address
/// made from a label. The step the App verifies carries those rows.
#[test]
fn exact_recorder_rows_replace_the_converted_charge_its_position_and_address() {
    use crate::{
        hub_pack::ProjectionFixedNumericV2_2,
        source_db_reader::LiveSessionRows,
        sync::physical_fragments::tests::{physical_address, physical_charge, physical_charging_process, physical_position},
    };
    let mut fx = Fx::new();
    let (charge_id, mutations) = fx.charge(2, T0, "Somewhere New", true);
    let sample_ids: Vec<i64> =
        mutations.iter().filter(|mutation| mutation.entity == "charge_sample").map(|mutation| mutation.entity_id).collect();
    let parked = HEAD_ID_BOUND + 4_321;
    let mut process = physical_charging_process(i32::try_from(charge_id).unwrap(), ProjectionFixedNumericV2_2::Finite(420));
    process.position_id = i32::try_from(parked).unwrap();
    process.address_id = Some(40);
    let mut position = physical_position();
    position.id = i32::try_from(parked).unwrap();
    position.drive_id = None;
    // Not a whole millisecond: the read model's milliseconds cannot carry it.
    position.date_pg_us = 818_000_000_123_456;
    position.latitude_e6 = ProjectionFixedNumericV2_2::Finite(52_000_001);
    let sessions = LiveSessionRows {
        charging_processes: vec![process],
        positions: vec![position],
        charges: sample_ids.iter().map(|id| physical_charge(i32::try_from(*id).unwrap(), i32::try_from(charge_id).unwrap())).collect(),
        addresses: vec![physical_address(40)],
        ..LiveSessionRows::default()
    };
    let exact_rows = super::convert::exact_session_rows(&sessions).unwrap();
    assert_eq!(exact_rows.len(), 1 + 1 + sample_ids.len() + 1);
    let exact = super::store::exact_rows_by_key(exact_rows.clone());
    assert!(matches!(fx.store.apply_mutations_exact(fx.vehicle, &mutations, &exact).unwrap(), ApplyOutcome::Applied { .. }));

    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    for expected in &exact_rows {
        let stored = rows.iter().find(|row| row.table == expected.table && row.id == expected.id);
        assert_eq!(stored.map(LiveRow::digest), Some(expected.digest()), "{} {} is the recorder's row", expected.table, expected.id);
    }
    let charge = rows.iter().find(|row| row.table == "charging_processes").unwrap();
    assert_eq!((charge.int("position_id"), charge.int("address_id")), (Some(parked), Some(40)));
    assert!(!rows.iter().any(|row| row.table == "positions" && row.id >= SYNTH_POSITION_ID_BASE), "no synthetic position");
    assert!(!rows.iter().any(|row| row.table == "addresses" && row.id != 40), "no address made from a label");
    let position = rows.iter().find(|row| row.table == "positions" && row.id == parked).unwrap();
    assert_eq!(position.int("date_pg_us"), Some(818_000_000_123_456));

    let step = fx.step();
    verify_like_app(&step, &fx).unwrap();
}

/// Review H-3, second round: a new charge at a standalone position whose ID is
/// at or below the head's highest position ID (a head position edited since,
/// or one committed out of order that the head never held) stores and sends
/// the recorder's row with the charge, so the App never keeps the old one or
/// an unresolved reference.
#[test]
fn a_new_charge_at_a_position_below_the_head_maximum_sends_the_recorder_row() {
    use crate::{
        hub_pack::ProjectionFixedNumericV2_2,
        source_db_reader::LiveSessionRows,
        sync::physical_fragments::tests::{physical_charge, physical_charging_process, physical_position},
    };
    let mut fx = Fx::new();
    let (charge_id, mutations) = fx.charge(2, T0, "Somewhere New", true);
    let sample_ids: Vec<i64> =
        mutations.iter().filter(|mutation| mutation.entity == "charge_sample").map(|mutation| mutation.entity_id).collect();
    let parked = HEAD_ID_BOUND - 7;
    assert!(parked <= fx.store.head_max_id(fx.vehicle, "positions").unwrap(), "a position ID the head range covers");
    let mut process = physical_charging_process(i32::try_from(charge_id).unwrap(), ProjectionFixedNumericV2_2::Finite(420));
    process.position_id = i32::try_from(parked).unwrap();
    process.address_id = None;
    let mut position = physical_position();
    position.id = i32::try_from(parked).unwrap();
    position.drive_id = None;
    position.latitude_e6 = ProjectionFixedNumericV2_2::Finite(52_000_777);
    let sessions = LiveSessionRows {
        charging_processes: vec![process],
        positions: vec![position],
        charges: sample_ids.iter().map(|id| physical_charge(i32::try_from(*id).unwrap(), i32::try_from(charge_id).unwrap())).collect(),
        ..LiveSessionRows::default()
    };
    let exact_rows = super::convert::exact_session_rows(&sessions).unwrap();
    let exact = super::store::exact_rows_by_key(exact_rows.clone());
    assert!(matches!(fx.store.apply_mutations_exact(fx.vehicle, &mutations, &exact).unwrap(), ApplyOutcome::Applied { .. }));
    let rows = fx.store.rows(fx.vehicle, true).unwrap();
    let expected = exact_rows.iter().find(|row| row.table == "positions" && row.id == parked).unwrap();
    let stored = rows.iter().find(|row| row.table == "positions" && row.id == parked);
    assert_eq!(stored.map(LiveRow::digest), Some(expected.digest()), "the charge's position is the recorder's row");
    let step = fx.step();
    verify_like_app(&step, &fx).unwrap();
}

#[test]
fn handback_overlay_uses_source_session_bounds_even_on_a_previously_bound_head() {
    use crate::db::hub_ids::HUB_ID_BASE;
    use super::store::overlay_table_max;

    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE drives(id INTEGER PRIMARY KEY);
                      CREATE TABLE charging_processes(id INTEGER PRIMARY KEY);
                      INSERT INTO drives VALUES (1000)").unwrap();
    for table in ["drives", "charging_processes"] {
        db.execute(&format!("INSERT INTO {table} VALUES (?1)"), [HUB_ID_BASE]).unwrap();
    }
    let mut fx = Fx::new();
    let mut old = fx.seed.clone();
    old.max_ids.insert("drives", HUB_ID_BASE);
    old.max_ids.insert("charging_processes", HUB_ID_BASE);
    fx.head = head_identity(2);
    fx.store.rotate_head(fx.vehicle, &fx.head, &old, 0, T0).unwrap();
    let repaired = fx.store.source_session_bounds(fx.vehicle, || {
        let mut seed = HeadSeed::default();
        for table in ["drives", "charging_processes"] {
            if let Some(id) = overlay_table_max(&db, table)? {
                seed.max_ids.insert(table, id);
            }
        }
        Ok(seed)
    }).unwrap();
    assert_eq!(repaired, (1000, 0));
    fx.store = LiveStore::open(&fx.dir.path().join("live.sqlite")).unwrap();
    assert_eq!(fx.store.source_session_bounds(fx.vehicle, || panic!("already repaired")).unwrap(), repaired);

    let (_, drives) = fx.drive(12, T0, ("Home, 1 High Street", "Work, Station Road"), true);
    let (_, charges) = fx.charge(3, T0 + 60_000, "Home, 1 High Street", true);
    assert!(matches!(fx.apply(&drives), ApplyOutcome::Applied { .. }));
    assert!(matches!(fx.apply(&charges), ApplyOutcome::Applied { .. }));
    let mut step = fx.step();
    assert_eq!(step.impacted_roots, 2);
    verify_like_app(&step, &fx).unwrap();
    fx.store.commit_step(&mut step, T0 + 300_000).unwrap();

    fx.next_drive = 999;
    let (_, edit) = fx.drive(2, T0, ("Home, 1 High Street", "Work, Station Road"), true);
    assert_eq!(fx.apply(&edit), ApplyOutcome::NeedsRotation(RotationReason::HeadRootEdit));
}

/// Every reason decides whether it pauses; one this build does not know
/// pauses (fails closed).
#[test]
fn only_a_regression_or_a_doubtful_commitment_pauses_and_unknown_reasons_pause() {
    use super::store::PendingRotation;
    let pausing = [RotationReason::LiveRegression, RotationReason::CommitmentRepair, RotationReason::CommitmentUnknown];
    for reason in [
        RotationReason::Tombstone,
        RotationReason::UnsupportedEntity,
        RotationReason::HeadRootEdit,
        RotationReason::OrphanChild,
        RotationReason::MissingSeed,
        RotationReason::RootTooLarge,
        RotationReason::LiveRegression,
        RotationReason::CommitmentRepair,
        RotationReason::CommitmentUnknown,
    ] {
        assert_eq!(reason.pauses_live_service(), pausing.contains(&reason), "{reason:?}");
        assert_eq!(RotationReason::parse(reason.as_str()), Some(reason));
    }
    let unknown = PendingRotation {
        stored: "a_reason_from_a_later_build".into(),
        reason: RotationReason::parse("a_reason_from_a_later_build"),
        requested_at_ms: None,
        roots: String::new(),
    };
    assert!(unknown.pauses_live_service());
}

/// The first request is kept, except that a pausing reason replaces one
/// that does not; the fold's age runs from the first request, and the roots
/// that forced it are recorded.
#[test]
fn a_pausing_rotation_replaces_a_pending_one_that_does_not_pause() {
    let mut fx = Fx::new();
    let mut tomb = fx.mutation("drive", 2_500, json!({}));
    tomb.operation = "tombstone".into();
    let log = crate::test_log_capture::during(|| {
        assert_eq!(fx.apply(&[tomb]), ApplyOutcome::NeedsRotation(RotationReason::Tombstone));
    });
    let event = log.lines().find(|line| line.contains("live head fold requested")).expect("fold event");
    assert!(event.contains("tombstone"));
    assert!(!event.contains(&fx.vehicle.to_string()));
    assert!(!event.contains("2500"));
    let first = fx.store.rotation_requested(fx.vehicle).unwrap().expect("pending");
    assert_eq!(first.reason, Some(RotationReason::Tombstone));
    assert_eq!(first.roots, "drives:2500");
    let at = first.requested_at_ms.expect("requested at");
    assert!(!first.pauses_live_service());

    // A later change a step cannot carry keeps the first answer.
    fx.store.request_rotation_for(fx.vehicle, RotationReason::HeadRootEdit, &[("drives", 7)]).unwrap();
    assert_eq!(fx.store.rotation_requested(fx.vehicle).unwrap().unwrap(), first);

    // A regression replaces it; the fold's age is kept.
    fx.store.connection.execute("UPDATE live_heads SET rotation_requested_at_ms = ?1", [at - 60_000]).unwrap();
    fx.store.request_rotation(fx.vehicle, RotationReason::LiveRegression).unwrap();
    let paused = fx.store.rotation_requested(fx.vehicle).unwrap().unwrap();
    assert_eq!(paused.reason, Some(RotationReason::LiveRegression));
    assert!(paused.pauses_live_service());
    assert_eq!(paused.requested_at_ms, Some(at - 60_000));
    assert_eq!(paused.age_secs(at), Some(60));
    assert_eq!(paused.roots, "");

    // A pausing reason is never replaced, by any reason.
    fx.store.request_rotation(fx.vehicle, RotationReason::CommitmentRepair).unwrap();
    fx.store.request_rotation(fx.vehicle, RotationReason::Tombstone).unwrap();
    assert_eq!(fx.store.rotation_requested(fx.vehicle).unwrap().unwrap(), paused);

    // An unknown stored reason (another build's) is kept: it already pauses.
    fx.store.connection.execute("UPDATE live_heads SET rotation_reason = 'a_reason_from_a_later_build'", []).unwrap();
    fx.store.request_rotation(fx.vehicle, RotationReason::LiveRegression).unwrap();
    assert_eq!(
        fx.store.rotation_requested(fx.vehicle).unwrap().unwrap().stored,
        "a_reason_from_a_later_build"
    );
}

/// A store an earlier build created (no rotation time or roots) opens, and
/// its pending rotation reads with an unknown age.
#[test]
fn a_store_without_the_rotation_detail_columns_is_upgraded_in_place() {
    let fx = Fx::new();
    let path = fx.dir.path().join("live.sqlite");
    {
        let old = Connection::open(&path).unwrap();
        old.execute_batch(
            "ALTER TABLE live_heads DROP COLUMN rotation_requested_at_ms;
             ALTER TABLE live_heads DROP COLUMN rotation_roots;
             UPDATE live_heads SET rotation_reason = 'head_root_edit';",
        )
        .unwrap();
    }
    let reopened = LiveStore::open(&path).unwrap();
    let pending = reopened.rotation_requested(fx.vehicle).unwrap().expect("pending");
    assert_eq!(pending.reason, Some(RotationReason::HeadRootEdit));
    assert_eq!(pending.requested_at_ms, None);
    assert_eq!(pending.age_secs(0), None);
    reopened.request_rotation(fx.vehicle, RotationReason::LiveRegression).unwrap();
    let paused = reopened.rotation_requested(fx.vehicle).unwrap().unwrap();
    assert_eq!(paused.reason, Some(RotationReason::LiveRegression));
    assert!(paused.requested_at_ms.is_some(), "an unknown age starts at the replacing request");
}
