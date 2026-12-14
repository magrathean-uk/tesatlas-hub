// SPDX-License-Identifier: AGPL-3.0-only

// An open drive or charge the recorder is still writing stays out of the
// head, with its children and the relation rows only it names, so its close
// reaches the App as a new live root instead of an edit of a head root. A
// session the recorder never closed is published as it stands.

use std::collections::BTreeSet;

use rusqlite::Connection;
use tempfile::tempdir;

use super::{
    tests::{
        binding, decode_pack, physical_address, physical_charge, physical_charging_process,
        physical_drive, physical_position, seed_roots, sequence, snapshot_id,
    },
    *,
};
use crate::{
    hub_pack::{ProjectionFixedNumericV2_2, ProjectionStateStatusV2_2},
    source_db_stage::SourceDbStageLimits,
    storage::db::HubStore,
};

const HOUR: i64 = 3_600 * 1_000_000;
const DAY: i64 = 24 * HOUR;
/// 1 December 2026, in PostgreSQL microseconds.
const T: i64 = 849_398_400_000_000;

fn limits() -> SourceDbStageLimits {
    SourceDbStageLimits {
        max_rows: 256,
        max_stage_bytes: 4 * 1024 * 1024,
        minimum_free_bytes: 0,
    }
}

fn drive(id: i32, start: i64, end: Option<i64>, address: Option<i32>) -> SourceDbDrivePhysicalV2_2 {
    SourceDbDrivePhysicalV2_2 {
        id,
        start_date_pg_us: start,
        end_date_pg_us: end,
        start_position_id: None,
        start_address_id: address,
        ..physical_drive()
    }
}

fn position(id: i32, drive_id: Option<i32>, at: i64) -> SourceDbPositionPhysicalV2_2 {
    SourceDbPositionPhysicalV2_2 {
        id,
        drive_id,
        date_pg_us: at,
        ..physical_position()
    }
}

fn process(id: i32, position_id: i32, start: i64, end: Option<i64>) -> SourceDbChargingProcessPhysicalV2_2 {
    SourceDbChargingProcessPhysicalV2_2 {
        position_id,
        start_date_pg_us: start,
        end_date_pg_us: end,
        ..physical_charging_process(id, ProjectionFixedNumericV2_2::Finite(100))
    }
}

/// A recorder's history: closed drive 30 (positions 40 and 41, address 70)
/// and closed charge 50 at position 41 (samples 60 and 61).
fn base_stage(directory: &std::path::Path) -> SourceDbStage {
    let mut stage = SourceDbStage::create_physical_v3(directory.join("imports"), limits()).expect("stage");
    seed_roots(&mut stage);
    stage.insert(SourceDbStageTable::Addresses, 70, &physical_address(70)).unwrap();
    stage.insert(SourceDbStageTable::Drives, 30, &drive(30, T, Some(T + HOUR), Some(70))).unwrap();
    stage.insert(SourceDbStageTable::Positions, 40, &position(40, Some(30), T)).unwrap();
    stage.insert(SourceDbStageTable::Positions, 41, &position(41, Some(30), T + HOUR)).unwrap();
    stage.insert(SourceDbStageTable::ChargingProcesses, 50, &process(50, 41, T + 2 * HOUR, Some(T + 3 * HOUR))).unwrap();
    for (id, at) in [(60, T + 2 * HOUR), (61, T + 3 * HOUR)] {
        let sample = SourceDbChargePhysicalV2_2 { date_pg_us: at, ..physical_charge(id, 50) };
        stage.insert(SourceDbStageTable::Charges, i64::from(id), &sample).unwrap();
    }
    stage
}

/// An open drive 31 at `start`, with positions 42 and 43 and address 71,
/// which nothing else names.
fn add_open_drive(stage: &mut SourceDbStage, start: i64) {
    stage.insert(SourceDbStageTable::Addresses, 71, &physical_address(71)).unwrap();
    stage.insert(SourceDbStageTable::Drives, 31, &drive(31, start, None, Some(71))).unwrap();
    stage.insert(SourceDbStageTable::Positions, 42, &position(42, Some(31), start)).unwrap();
    stage.insert(SourceDbStageTable::Positions, 43, &position(43, Some(31), start + HOUR / 2)).unwrap();
}

/// An open charge 51 at `start`, at a stationary position 44, with samples
/// 62 and 63.
fn add_open_charge(stage: &mut SourceDbStage, start: i64) {
    stage.insert(SourceDbStageTable::Positions, 44, &position(44, None, start)).unwrap();
    stage.insert(SourceDbStageTable::ChargingProcesses, 51, &process(51, 44, start, None)).unwrap();
    for (id, at) in [(62, start), (63, start + HOUR / 2)] {
        let sample = SourceDbChargePhysicalV2_2 { date_pg_us: at, ..physical_charge(id, 51) };
        stage.insert(SourceDbStageTable::Charges, i64::from(id), &sample).unwrap();
    }
}

fn add_state(stage: &mut SourceDbStage, id: i32, start: i64) {
    let state = SourceDbStatePhysicalV2_2 {
        id,
        car_id: 1,
        state: ProjectionStateStatusV2_2::Online,
        start_date_pg_us: start,
        end_date_pg_us: None,
    };
    stage.insert(SourceDbStageTable::States, i64::from(id), &state).unwrap();
}

#[derive(Debug, Default, PartialEq, Eq)]
struct HeadIds {
    drives: BTreeSet<i32>,
    positions: BTreeSet<i32>,
    charging_processes: BTreeSet<i32>,
    charges: BTreeSet<i32>,
    addresses: BTreeSet<i32>,
}

fn ids(set: &[i32]) -> BTreeSet<i32> {
    set.iter().copied().collect()
}

/// The ids every chunk of `candidate` holds, per table.
fn head_ids(candidate: &StagedPhysicalProjectionV3, scratch: &std::path::Path) -> HeadIds {
    let mut head = HeadIds::default();
    for (ordinal, chunk) in candidate.chunks.iter().enumerate() {
        let decoded = scratch.join(format!("chunk-{ordinal}-{}.sqlite", chunk.metadata.pack_id));
        decode_pack(chunk, &decoded);
        let connection = Connection::open(&decoded).expect("decoded chunk");
        for (table, into) in [
            ("drives", &mut head.drives),
            ("positions", &mut head.positions),
            ("charging_processes", &mut head.charging_processes),
            ("charges", &mut head.charges),
            ("addresses", &mut head.addresses),
        ] {
            let mut statement = connection.prepare(&format!("SELECT id FROM {table}")).expect("query");
            let rows = statement.query_map([], |row| row.get::<_, i32>(0)).expect("rows");
            into.extend(rows.map(|row| row.expect("id")));
        }
    }
    head
}

/// The head both layouts build from `stage`: they must agree.
fn head_of(stage: &SourceDbStage, directory: &std::path::Path) -> HeadIds {
    let store = HubStore::initialize(directory.join("hub")).expect("store");
    let writer = ProjectionPackWriter::new(store.packs_dir());
    let key = CursorKey::from_bytes([9; 32]);
    let bound = write_staged_physical_updates_snapshot_v3(stage, &writer, binding(), snapshot_id(), sequence(), &key)
        .expect("head-bound head");
    let stable = write_staged_physical_stable_snapshot_v3(stage, &writer, binding(), snapshot_id(), sequence(), &key)
        .expect("stable head");
    let scratch = directory.join("decoded");
    std::fs::create_dir_all(&scratch).unwrap();
    let head = head_ids(&bound, &scratch);
    assert_eq!(head_ids(&stable, &scratch), head, "both layouts hold the same rows");
    head
}

#[test]
fn an_open_drive_the_recorder_is_writing_stays_out_of_the_head_with_its_positions_and_address() {
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    stage.seal().unwrap();
    let withheld = withheld_open_sessions(&stage).unwrap();
    assert_eq!(withheld.drives, ids(&[31]));
    assert!(withheld.charging_processes.is_empty());
    let head = head_of(&stage, temporary.path());
    assert_eq!(head.drives, ids(&[30]));
    assert_eq!(head.positions, ids(&[40, 41]));
    assert_eq!(head.addresses, ids(&[70]), "the address only the open drive names stays out");
    assert_eq!(head.charging_processes, ids(&[50]));
    assert_eq!(head.charges, ids(&[60, 61]));
}

#[test]
fn an_open_charge_the_recorder_is_writing_stays_out_of_the_head_with_its_samples() {
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_charge(&mut stage, T + 4 * HOUR);
    stage.seal().unwrap();
    let withheld = withheld_open_sessions(&stage).unwrap();
    assert_eq!(withheld.charging_processes, ids(&[51]));
    assert!(withheld.drives.is_empty());
    let head = head_of(&stage, temporary.path());
    assert_eq!(head.charging_processes, ids(&[50]));
    assert_eq!(head.charges, ids(&[60, 61]));
    assert_eq!(head.positions, ids(&[40, 41, 44]), "the charge's stationary position is history of its own");
    assert_eq!(head.drives, ids(&[30]));
}

#[test]
fn a_drive_open_longer_than_the_cut_off_is_published_as_it_stands() {
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    // The recorder kept recording states for more than seven days after it.
    add_state(&mut stage, 90, T + 4 * HOUR + OPEN_SESSION_CUTOFF_PG_US + 1);
    stage.seal().unwrap();
    assert!(withheld_open_sessions(&stage).unwrap().is_empty());
    let head = head_of(&stage, temporary.path());
    assert_eq!(head.drives, ids(&[30, 31]));
    assert_eq!(head.positions, ids(&[40, 41, 42, 43]));
    assert_eq!(head.addresses, ids(&[70, 71]));
}

#[test]
fn a_drive_open_up_to_the_cut_off_is_still_withheld() {
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    add_state(&mut stage, 90, T + 4 * HOUR + OPEN_SESSION_CUTOFF_PG_US);
    stage.seal().unwrap();
    assert_eq!(withheld_open_sessions(&stage).unwrap().drives, ids(&[31]));
}

#[test]
fn an_open_session_with_later_history_is_published_as_it_stands() {
    // A drive the recorder never closed, then a charge: the drive is not the
    // session being written, and holding it back would hide later history.
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    stage.insert(SourceDbStageTable::Positions, 44, &position(44, None, T + 6 * HOUR)).unwrap();
    stage.insert(SourceDbStageTable::ChargingProcesses, 52, &process(52, 44, T + 6 * HOUR, Some(T + 7 * HOUR))).unwrap();
    stage.seal().unwrap();
    assert!(withheld_open_sessions(&stage).unwrap().is_empty());
    let head = head_of(&stage, temporary.path());
    assert_eq!(head.drives, ids(&[30, 31]));
    assert_eq!(head.charging_processes, ids(&[50, 52]));
}

#[test]
fn an_open_drive_below_a_higher_source_id_is_published_as_it_stands() {
    // Its close would be an edit below the head's highest drive ID anyway.
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    stage.insert(SourceDbStageTable::Drives, 32, &drive(32, T - DAY, Some(T - DAY + HOUR), None)).unwrap();
    stage.seal().unwrap();
    assert!(withheld_open_sessions(&stage).unwrap().is_empty());
    assert_eq!(head_of(&stage, temporary.path()).drives, ids(&[30, 31, 32]));
}

#[test]
fn an_open_drive_a_published_charge_stands_on_is_published() {
    // The head never names a position it lacks.
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    add_open_drive(&mut stage, T + 4 * HOUR);
    stage.insert(SourceDbStageTable::ChargingProcesses, 52, &process(52, 43, T - DAY, Some(T - DAY + HOUR))).unwrap();
    stage.seal().unwrap();
    assert!(withheld_open_sessions(&stage).unwrap().is_empty());
    let head = head_of(&stage, temporary.path());
    assert!(head.drives.contains(&31) && head.positions.contains(&43));
}

#[test]
fn a_closed_history_publishes_every_row() {
    let temporary = tempdir().unwrap();
    let mut stage = base_stage(temporary.path());
    stage.seal().unwrap();
    assert!(withheld_open_sessions(&stage).unwrap().is_empty());
    let head = head_of(&stage, temporary.path());
    assert_eq!(head.drives, ids(&[30]));
    assert_eq!(head.charging_processes, ids(&[50]));
}
