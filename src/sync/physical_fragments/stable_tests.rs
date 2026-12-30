// SPDX-License-Identifier: AGPL-3.0-only

//! Stable-chunk proofs: identical rows give identical packs, and one new day
//! of rows changes only its own month's packs.

use std::{collections::HashSet, fs::File, io::BufReader};

use rusqlite::Connection;
use tempfile::tempdir;

use super::*;
use crate::{
    hub_pack::{ProjectionFixedNumericV2_2, ProjectionStateStatusV2_2},
    source_db_projection::{
        SourceDbCarPhysicalV2_2, SourceDbCarSettingsPhysicalV2_2, SourceDbSettingsPhysicalV2_2,
    },
    source_db_stage::SourceDbStageLimits,
    storage::db::HubStore,
    sync::physical_fragments::tests::{
        binding, decode_pack, physical_address, physical_charge, physical_charging_process,
        physical_drive, physical_geofence, physical_position,
    },
};

/// The selected car's three root rows (car 1), with the car and the global
/// settings last updated at `updated_at_pg_us`.
fn seed_roots_at(stage: &mut SourceDbStage, updated_at_pg_us: i64) {
    use crate::hub_pack::{
        ProjectionPreferredRangeV2_2, ProjectionUnitOfLengthV2_2, ProjectionUnitOfPressureV2_2,
        ProjectionUnitOfTemperatureV2_2,
    };
    let settings = SourceDbSettingsPhysicalV2_2 {
        id: 1,
        unit_of_length: ProjectionUnitOfLengthV2_2::Kilometers,
        unit_of_temperature: ProjectionUnitOfTemperatureV2_2::Celsius,
        unit_of_pressure: ProjectionUnitOfPressureV2_2::Bar,
        preferred_range: ProjectionPreferredRangeV2_2::Rated,
        base_url: None,
        grafana_url: None,
        language: "en".into(),
        theme_mode: "system".into(),
        inserted_at_pg_us: 0,
        updated_at_pg_us,
    };
    let car_settings = SourceDbCarSettingsPhysicalV2_2 {
        id: 9,
        suspend_min: 21,
        suspend_after_idle_min: 15,
        req_not_unlocked: false,
        free_supercharging: false,
        use_streaming_api: true,
        enabled: true,
        lfp_battery: false,
    };
    let car = SourceDbCarPhysicalV2_2 {
        id: 1,
        eid: 100,
        vid: 200,
        vin: Some("physical-vin".into()),
        name: Some("physical-car".into()),
        model: Some("3".into()),
        efficiency: Some(0.153),
        trim_badging: None,
        marketing_name: None,
        exterior_color: None,
        wheel_type: None,
        spoiler_type: None,
        display_priority: 1,
        inserted_at_pg_us: 0,
        updated_at_pg_us,
        settings_id: car_settings.id,
    };
    stage
        .insert(SourceDbStageTable::GlobalSettings, settings.id, &settings)
        .expect("settings root");
    stage
        .insert(
            SourceDbStageTable::CarSettings,
            car_settings.id,
            &car_settings,
        )
        .expect("car settings root");
    stage
        .insert(SourceDbStageTable::Cars, i64::from(car.id), &car)
        .expect("car root");
}

/// Days from 1970-01-01 to a proleptic Gregorian date.
fn unix_days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn pg_us(year: i64, month: i64, day: i64, second: i64) -> i64 {
    (unix_days(year, month, day) - PG_EPOCH_UNIX_DAYS) * MICROS_PER_DAY + second * 1_000_000
}

#[test]
fn months_follow_the_utc_calendar() {
    assert_eq!(Month::of_pg_us(0).label(), "2000-01");
    assert_eq!(Month::of_pg_us(-1).label(), "1999-12");
    assert_eq!(
        Month::of_pg_us(pg_us(2026, 2, 28, 86_399)).label(),
        "2026-02"
    );
    assert_eq!(Month::of_pg_us(pg_us(2026, 3, 1, 0)).label(), "2026-03");
    assert_eq!(Month::of_pg_us(pg_us(2028, 2, 29, 0)).label(), "2028-02");
    assert_eq!(
        Month::of_pg_us(pg_us(2026, 12, 31, 86_399)).label(),
        "2026-12"
    );
    assert!(Month::of_pg_us(pg_us(2026, 12, 31, 0)) < Month::of_pg_us(pg_us(2027, 1, 1, 0)));
    // Sentinels group deterministically instead of panicking.
    assert_eq!(Month::of_pg_us(i64::MAX), Month::of_pg_us(i64::MAX));
    assert!(Month::of_pg_us(i64::MIN) < Month::of_pg_us(0));
    // Every day of 2024 maps to its own month.
    let mut counts = BTreeMap::new();
    for ordinal in 0..366 {
        let month = Month::of_pg_us(
            (unix_days(2024, 1, 1) + ordinal - PG_EPOCH_UNIX_DAYS) * MICROS_PER_DAY,
        );
        *counts.entry(month).or_insert(0) += 1;
    }
    assert_eq!(counts.len(), 12);
    assert_eq!(
        counts[&Month {
            year: 2024,
            month: 2
        }],
        29
    );
}

/// A deterministic synthetic history: `months` calendar months from
/// `first_year`-01, each with drives, positions, charging processes with
/// charges, states and one update; ids grow with time.
struct History {
    months: i64,
    positions_per_month: i64,
    drives_per_month: i64,
    /// Rows of one more day appended in the last month.
    extra_day: bool,
    /// `updated_at` of the car and settings root rows.
    roots_updated_at_pg_us: i64,
}

const FIRST_YEAR: i64 = 2025;
const STATES_PER_MONTH: i64 = 8;
const CHARGES_PER_PROCESS: i64 = 9;
const PROCESSES_PER_MONTH: i64 = 4;

fn month_of_index(index: i64) -> (i64, i64) {
    (FIRST_YEAR + index / 12, index % 12 + 1)
}

fn insert_history(stage: &mut SourceDbStage, history: &History) {
    seed_roots_at(stage, history.roots_updated_at_pg_us);
    for id in 1..=5 {
        stage
            .insert(
                SourceDbStageTable::Addresses,
                id.into(),
                &physical_address(id),
            )
            .expect("address");
    }
    for id in 1..=2 {
        stage
            .insert(
                SourceDbStageTable::Geofences,
                id.into(),
                &physical_geofence(id),
            )
            .expect("geofence");
    }
    let mut positions = Vec::new();
    let mut drives = Vec::new();
    let mut processes = Vec::new();
    let mut charges = Vec::new();
    let mut states = Vec::new();
    for index in 0..history.months {
        let (year, month) = month_of_index(index);
        let last = index == history.months - 1;
        let extra = i64::from(last && history.extra_day);
        for n in 0..history.drives_per_month {
            let id = i32::try_from(index * history.drives_per_month + n + 1).expect("id");
            let mut drive = physical_drive();
            drive.id = id;
            drive.start_date_pg_us = pg_us(year, month, 1 + n % 20, 100 + n);
            drive.end_date_pg_us = Some(drive.start_date_pg_us + 600_000_000);
            drive.start_address_id = Some(1 + id % 5);
            drive.end_address_id = Some(1 + (id + 1) % 5);
            drive.start_geofence_id = Some(1 + id % 2);
            drives.push((i64::from(id), drive));
        }
        for n in 0..history.positions_per_month {
            let id = i32::try_from(index * history.positions_per_month + n + 1).expect("id");
            let mut position = physical_position();
            position.id = id;
            position.drive_id = Some(
                i32::try_from(index * history.drives_per_month + n % history.drives_per_month + 1)
                    .expect("drive id"),
            );
            position.date_pg_us = pg_us(year, month, 1 + n % 25, n);
            position.battery_level = Some(i16::try_from(n % 100).expect("level"));
            positions.push((i64::from(id), position));
        }
        for n in 0..PROCESSES_PER_MONTH {
            let id = i32::try_from(index * PROCESSES_PER_MONTH + n + 1).expect("id");
            let mut process = physical_charging_process(
                id,
                ProjectionFixedNumericV2_2::Finite(1_000 + i64::from(id)),
            );
            process.start_date_pg_us = pg_us(year, month, 2 + n, 7);
            process.address_id = Some(1 + id % 5);
            process.geofence_id = Some(1 + id % 2);
            processes.push((i64::from(id), process));
            for c in 0..CHARGES_PER_PROCESS {
                let charge_id =
                    i32::try_from((index * PROCESSES_PER_MONTH + n) * CHARGES_PER_PROCESS + c + 1)
                        .expect("charge id");
                charges.push((i64::from(charge_id), physical_charge(charge_id, id)));
            }
        }
        for n in 0..STATES_PER_MONTH {
            let id = i32::try_from(index * STATES_PER_MONTH + n + 1).expect("id");
            states.push((
                i64::from(id),
                SourceDbStatePhysicalV2_2 {
                    id,
                    car_id: 1,
                    state: ProjectionStateStatusV2_2::Online,
                    start_date_pg_us: pg_us(year, month, 1 + n, 5),
                    end_date_pg_us: None,
                },
            ));
        }
        if extra == 1 {
            // One more day: 90 positions, 2 drives, a charge session, a state.
            let day = 28;
            let base_position = history.months * history.positions_per_month;
            for n in 0..90 {
                let id = i32::try_from(base_position + n + 1).expect("id");
                let mut position = physical_position();
                position.id = id;
                position.drive_id =
                    Some(i32::try_from(history.months * history.drives_per_month + 1).expect("id"));
                position.date_pg_us = pg_us(year, month, day, n);
                positions.push((i64::from(id), position));
            }
            for n in 0..2 {
                let id =
                    i32::try_from(history.months * history.drives_per_month + n + 1).expect("id");
                let mut drive = physical_drive();
                drive.id = id;
                drive.start_date_pg_us = pg_us(year, month, day, 100 + n);
                drive.end_date_pg_us = Some(drive.start_date_pg_us + 600_000_000);
                drive.start_address_id = Some(1 + id % 5);
                drives.push((i64::from(id), drive));
            }
            let id = i32::try_from(history.months * PROCESSES_PER_MONTH + 1).expect("id");
            let mut process = physical_charging_process(id, ProjectionFixedNumericV2_2::Finite(5));
            process.start_date_pg_us = pg_us(year, month, day, 9);
            process.address_id = Some(1 + id % 5);
            process.geofence_id = Some(1 + id % 2);
            processes.push((i64::from(id), process));
            for c in 0..CHARGES_PER_PROCESS {
                let charge_id = i32::try_from(
                    history.months * PROCESSES_PER_MONTH * CHARGES_PER_PROCESS + c + 1,
                )
                .expect("charge id");
                charges.push((i64::from(charge_id), physical_charge(charge_id, id)));
            }
            let id = i32::try_from(history.months * STATES_PER_MONTH + 1).expect("id");
            states.push((
                i64::from(id),
                SourceDbStatePhysicalV2_2 {
                    id,
                    car_id: 1,
                    state: ProjectionStateStatusV2_2::Asleep,
                    start_date_pg_us: pg_us(year, month, day, 5),
                    end_date_pg_us: None,
                },
            ));
        }
    }
    for page in positions.chunks(2_000) {
        stage
            .insert_page_parallel(SourceDbStageTable::Positions, page.iter().cloned())
            .expect("positions");
    }
    stage
        .insert_page_parallel(SourceDbStageTable::Drives, drives)
        .expect("drives");
    stage
        .insert_page_parallel(SourceDbStageTable::ChargingProcesses, processes)
        .expect("processes");
    stage
        .insert_page_parallel(SourceDbStageTable::Charges, charges)
        .expect("charges");
    stage
        .insert_page_parallel(SourceDbStageTable::States, states)
        .expect("states");
    super::super::tests::seed_updates(stage, &[1]);
}

fn sealed_history(dir: &std::path::Path, name: &str, history: &History) -> SourceDbStage {
    std::fs::create_dir_all(dir).expect("stage root");
    let mut stage = SourceDbStage::create_physical_v3(
        dir.join(name),
        SourceDbStageLimits {
            max_rows: 400_000,
            max_stage_bytes: 512 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("physical stage");
    insert_history(&mut stage, history);
    stage.seal().expect("sealed stage");
    stage
}

/// A small row cap, so that 250 positions a month still take three packs.
fn limits() -> SourceDbPhysicalFragmentLimits {
    SourceDbPhysicalFragmentLimits {
        max_rows_per_chunk: 100,
        max_projected_json_bytes: 8 * 1024 * 1024,
    }
}

/// For the tests of one pack's bytes, which need packs of a real size.
fn large_limits() -> SourceDbPhysicalFragmentLimits {
    SourceDbPhysicalFragmentLimits {
        max_rows_per_chunk: 1_000,
        ..limits()
    }
}

fn build(
    stage: &SourceDbStage,
    store: &HubStore,
    snapshot_id: Uuid,
    head_sequence: u64,
) -> StagedPhysicalProjectionV3 {
    build_for(stage, store, binding(), snapshot_id, head_sequence)
}

fn build_for(
    stage: &SourceDbStage,
    store: &HubStore,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    head_sequence: u64,
) -> StagedPhysicalProjectionV3 {
    write_staged_physical_stable_snapshot_v3_with_limits(
        stage,
        &ProjectionPackWriter::new(store.packs_dir()),
        binding,
        snapshot_id,
        SequenceRange {
            from_exclusive: head_sequence,
            to_inclusive: head_sequence,
        },
        &CursorKey::from_bytes([31; 32]),
        limits(),
    )
    .expect("stable candidate")
}

fn digests(candidate: &StagedPhysicalProjectionV3) -> Vec<(Uuid, String, u64)> {
    candidate
        .chunks
        .iter()
        .map(|chunk| {
            (
                chunk.metadata.pack_id,
                chunk.metadata.sha256.to_string(),
                chunk.metadata.compressed_bytes,
            )
        })
        .collect()
}

#[test]
fn the_same_rows_give_identical_pack_digests_under_any_head() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let history = History {
        months: 2,
        positions_per_month: 250,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let stage = sealed_history(temporary.path(), "stage", &history);
    let mut first = build(&stage, &store, Uuid::from_u128(0xa1), 1);
    let second = build(&stage, &store, Uuid::from_u128(0xb2), 9);
    assert_eq!(digests(&first), digests(&second));
    assert_ne!(first.manifest.snapshot_id, second.manifest.snapshot_id);
    assert_ne!(first.manifest.head_sequence, second.manifest.head_sequence);
    // The second build created nothing: it reused every pack of the first.
    assert!(
        second
            .chunks
            .iter()
            .all(|chunk| !chunk.may_remove_unpublished_file())
    );
    // Packs the Hub's own purpose check accepts, with no head named inside.
    first.verify_handback_packs().expect("stable packs verify");
    let decoded = temporary.path().join("first.sqlite");
    decode_pack(&first.chunks[0], &decoded);
    let connection = Connection::open(decoded).expect("decoded pack");
    let keys: HashSet<String> = connection
        .prepare("SELECT key FROM hub_pack_metadata")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("keys")
        .collect::<Result<_, _>>()
        .expect("collected keys");
    for key in ["snapshot_id", "ordinal", "base_sequence", "head_sequence"] {
        assert!(!keys.contains(key), "{key} must not be in a stable chunk");
    }
    assert!(keys.contains("chunk_scope"));
    // Manifest order is month, table group, part.
    let ordinals: Vec<u32> = first
        .manifest
        .chunks
        .iter()
        .map(|chunk| chunk.ordinal)
        .collect();
    assert_eq!(
        ordinals,
        (0..u32::try_from(ordinals.len()).unwrap()).collect::<Vec<_>>()
    );
    drop(File::open(&first.chunks[0].path).map(BufReader::new));
}

#[test]
fn one_new_day_changes_only_the_packs_of_its_month() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let before = History {
        months: 3,
        positions_per_month: 250,
        drives_per_month: 20,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let after = History {
        extra_day: true,
        ..before
    };
    let stage_before = sealed_history(temporary.path(), "before", &before);
    let head_one = build(&stage_before, &store, Uuid::from_u128(0xc1), 1);
    let stage_after = sealed_history(temporary.path(), "after", &after);
    let head_two = build(&stage_after, &store, Uuid::from_u128(0xc2), 2);

    let old: HashSet<String> = digests(&head_one)
        .into_iter()
        .map(|(_, sha, _)| sha)
        .collect();
    let new = digests(&head_two);
    let changed: Vec<Uuid> = new
        .iter()
        .filter(|(_, sha, _)| !old.contains(sha))
        .map(|(id, _, _)| *id)
        .collect();
    eprintln!(
        "stable chunks: {} packs; head two reuses {} of {} packs",
        head_one.chunks.len(),
        new.len() - changed.len(),
        new.len(),
    );

    // Everything that changed, or is new, belongs to the last month.
    let last = Month::of_pg_us(pg_us(FIRST_YEAR, 3, 1, 0));
    let last_month_ids: HashSet<Uuid> = [
        Stream::Drives,
        Stream::Charging,
        Stream::Positions,
        Stream::States,
    ]
    .into_iter()
    .flat_map(|stream| {
        (0..8).map(move |part| stable_pack_id(binding().vehicle_id, last, stream, part))
    })
    .collect();
    assert!(!changed.is_empty());
    for id in &changed {
        assert!(
            last_month_ids.contains(id),
            "pack {id} is outside the last month"
        );
    }
    // The packs of the other two months are byte-identical across the heads.
    let other_months: usize = new.len() - changed.len();
    assert!(other_months >= 2 * 4, "only {other_months} packs reused");
    let current: HashSet<String> = new.iter().map(|(_, sha, _)| sha.clone()).collect();
    for (id, sha, _) in digests(&head_one) {
        assert!(
            last_month_ids.contains(&id) || current.contains(&sha),
            "pack {id} of an earlier month is gone"
        );
    }
}

#[test]
fn a_new_head_builds_only_the_chunks_whose_rows_changed() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let before = History {
        months: 2,
        positions_per_month: 250,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let after = History {
        extra_day: true,
        ..before
    };
    let first = build(
        &sealed_history(temporary.path(), "before", &before),
        &store,
        Uuid::from_u128(0xc3),
        1,
    );
    assert_eq!(first.stable_inputs().len(), first.chunks.len() - 1, "all but the roots chunk");
    let content = store.packs_dir().join("sha256");
    let reuse = StableChunkReuse::new(content.clone(), first.stable_inputs().to_vec());
    let stage = sealed_history(temporary.path(), "after", &after);
    // Each build writes into its own directory, so a chunk that lies there was
    // built and one that lies in the store was taken over.
    let rebuild = |name: &str, reuse: &StableChunkReuse| {
        write_staged_physical_stable_snapshot_v3_with_reuse(
            &stage,
            &ProjectionPackWriter::new(temporary.path().join(name)),
            binding(),
            Uuid::from_u128(0xc4),
            SequenceRange {
                from_exclusive: 2,
                to_inclusive: 2,
            },
            &CursorKey::from_bytes([31; 32]),
            limits(),
            reuse,
        )
        .expect("stable candidate")
    };
    let built_whole = rebuild("whole", &StableChunkReuse::default());
    let taken_over = rebuild("taken-over", &reuse);
    assert_eq!(taken_over.manifest, built_whole.manifest);
    assert_eq!(taken_over.stable_inputs(), built_whole.stable_inputs());

    let last = Month::of_pg_us(pg_us(FIRST_YEAR, 2, 1, 0));
    let mut may_change: HashSet<Uuid> = [
        Stream::Drives,
        Stream::Charging,
        Stream::Positions,
        Stream::States,
    ]
    .into_iter()
    .flat_map(|stream| {
        (0..8).map(move |part| stable_pack_id(binding().vehicle_id, last, stream, part))
    })
    .collect();
    may_change.insert(stable_pack_id(binding().vehicle_id, ROOTS_MONTH, Stream::Roots, 0));
    let mut kept = None;
    for chunk in &taken_over.chunks {
        if chunk.path.starts_with(&content) {
            assert!(!chunk.may_remove_unpublished_file());
            kept = Some(chunk);
        } else {
            assert!(may_change.contains(&chunk.metadata.pack_id), "an unchanged chunk was built");
        }
    }

    // A stored chunk that no longer verifies is built again, byte for byte.
    let kept = kept.expect("a chunk taken over");
    std::fs::write(&kept.path, b"truncated").expect("damage the stored chunk");
    let repaired = rebuild("repaired", &reuse);
    assert_eq!(repaired.manifest, built_whole.manifest);
    let again = repaired
        .chunks
        .iter()
        .find(|chunk| chunk.metadata.pack_id == kept.metadata.pack_id)
        .expect("the same chunk");
    assert!(!again.path.starts_with(&content));
}

#[test]
fn the_writer_reads_each_new_pack_back_once() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let history = History {
        months: 1,
        positions_per_month: 2_500,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let stage = sealed_history(temporary.path(), "stage", &history);
    let writer = ProjectionPackWriter::with_limits(
        store.packs_dir(),
        ProtocolLimits::hub_sync_v1_1_3_schema_2_2(),
    );
    let sequence = SequenceRange {
        from_exclusive: 1,
        to_inclusive: 1,
    };
    let key = CursorKey::from_bytes([31; 32]);
    let assert_read_once = |name: &str, candidate: &StagedPhysicalProjectionV3| {
        let log = crate::hub_pack::take_verifications();
        for chunk in &candidate.chunks {
            let digest = chunk.metadata.sha256.to_string();
            let reads = log
                .iter()
                .filter(|check| check.place == "pack-reader" && check.object == digest)
                .count();
            assert_eq!(reads, 1, "{name}: each new pack is read back once");
        }
    };
    crate::hub_pack::take_verifications();
    let bound = write_staged_physical_updates_snapshot_v3_with_limits(
        &stage,
        &writer,
        binding(),
        Uuid::from_u128(0xd2),
        sequence,
        &key,
        large_limits(),
    )
    .expect("head-bound candidate");
    assert_read_once("head-bound", &bound);
    let stable = write_staged_physical_stable_snapshot_v3_with_limits(
        &stage,
        &writer,
        binding(),
        Uuid::from_u128(0xd2),
        sequence,
        &key,
        large_limits(),
    )
    .expect("stable candidate");
    assert_read_once("stable", &stable);
}

#[test]
fn pack_bytes_do_not_depend_on_the_compression_worker_count() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let history = History {
        months: 2,
        positions_per_month: 2_500,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let stage = sealed_history(temporary.path(), "stage", &history);
    let candidate = write_staged_physical_stable_snapshot_v3_with_limits(
        &stage,
        &ProjectionPackWriter::new(store.packs_dir()),
        binding(),
        Uuid::from_u128(0xd1),
        SequenceRange {
            from_exclusive: 1,
            to_inclusive: 1,
        },
        &CursorKey::from_bytes([31; 32]),
        large_limits(),
    )
    .expect("stable candidate");
    let chunk = candidate
        .chunks
        .iter()
        .max_by_key(|chunk| chunk.metadata.uncompressed_bytes)
        .expect("a chunk");
    let decoded = temporary.path().join("largest.sqlite");
    decode_pack(chunk, &decoded);
    for workers in [1, 2, 3, 4, 8] {
        let out = temporary.path().join(format!("workers-{workers}.zst"));
        File::create(&out).expect("destination");
        let (digest, bytes) =
            crate::hub_pack::compress_file_with_workers(&decoded, &out, workers).expect("compress");
        assert_eq!(digest, chunk.metadata.sha256, "{workers} workers");
        assert_eq!(bytes, chunk.metadata.compressed_bytes, "{workers} workers");
    }
}

#[test]
fn stable_heads_admit_and_rotate_through_the_catalogue_sharing_packs() {
    let temporary = tempdir().expect("temp dir");
    let root = temporary.path().join("hub");
    let store = HubStore::initialize(&root).expect("store");
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let binding = crate::sync::physical_fragments::tests::registered_admission_binding(&store);
    let before = History {
        months: 3,
        positions_per_month: 250,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    let after = History {
        extra_day: true,
        ..before
    };
    let stage_one = sealed_history(temporary.path(), "one", &before);
    let first = build_for(
        &stage_one,
        &store,
        binding.clone(),
        Uuid::from_u128(0xe1),
        1,
    );
    let stage_two = sealed_history(temporary.path(), "two", &after);
    let second = build_for(
        &stage_two,
        &store,
        binding.clone(),
        Uuid::from_u128(0xe2),
        2,
    );
    let shared: HashSet<_> = first
        .chunks
        .iter()
        .map(|chunk| chunk.metadata.sha256)
        .filter(|sha| {
            second
                .chunks
                .iter()
                .any(|chunk| chunk.metadata.sha256 == *sha)
        })
        .collect();
    assert!(shared.len() >= 10, "heads share {} packs", shared.len());

    let prior = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("first stable head is admitted");
    let now_ms = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis(),
    )
    .expect("milliseconds");
    let current = store
        .rotate_pending_physical_v3_admission_at(&gate, second, now_ms)
        .expect("second stable head rotates in and shares packs with the first");
    assert_eq!(current.head_sequence, 2);
    assert_ne!(current.snapshot_id, prior.snapshot_id);
    drop(gate);
    drop(store);
    let reopened = HubStore::initialize(&root).expect("reopened store");
    let again = reopened
        .pending_physical_v3_admission_for_vehicle(binding.vehicle_id)
        .expect("lookup")
        .expect("current head survives restart and re-verification");
    assert_eq!(again, current);
}

#[test]
fn published_vectors_match_the_profile_cases() {
    // The literals below are the values of protocol/profiles/hub-sync-v1/1.8.0/cases.json,
    // recomputed there by an independent implementation.
    for (pg_us, label) in [
        (0, "2000-01"),
        (-1, "1999-12"),
        (825_638_399_999_999, "2026-02"),
        (825_638_400_000_000, "2026-03"),
        (888_753_600_000_000, "2028-02"),
        (852_076_799_999_999, "2026-12"),
        (852_076_800_000_000, "2027-01"),
    ] {
        assert_eq!(Month::of_pg_us(pg_us).label(), label, "{pg_us}");
    }
    let vehicle = Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap();
    for (label, stream, part, expected) in [
        (
            "2026-03",
            Stream::Positions,
            0,
            "0dbfe357-6e9e-5579-b770-d56f9df4d9c1",
        ),
        (
            "2026-03",
            Stream::Positions,
            1,
            "eaeec198-5cdd-59d0-b4a5-b5e6dca1a313",
        ),
        (
            "2026-03",
            Stream::Drives,
            0,
            "0dfbf94f-69f2-564f-8896-93329cb887fc",
        ),
        (
            "2026-04",
            Stream::Charging,
            0,
            "148c15b1-24a6-5fd2-8364-f3db89310a50",
        ),
        (
            "2026-12",
            Stream::Updates,
            2,
            "4502a2cd-c60c-5a8b-ab6d-708a87e81660",
        ),
    ] {
        let month = Month {
            year: label[..4].parse().unwrap(),
            month: label[5..].parse().unwrap(),
        };
        assert_eq!(
            stable_pack_id(vehicle, month, stream, part).to_string(),
            expected,
            "{label}/{}/{part}",
            stream.label()
        );
    }
    assert_eq!(
        stable_pack_id(vehicle, ROOTS_MONTH, Stream::Roots, 0).to_string(),
        "cf9dd154-2e30-5b49-b4ab-c767eb508c19"
    );
}

/// Root rows (global settings, car, car settings) and all other rows of one
/// decoded chunk.
fn root_and_other_rows(chunk: &BuiltProjectionPack, decoded: &std::path::Path) -> (i64, i64) {
    decode_pack(chunk, decoded);
    let connection = Connection::open(decoded).expect("decoded pack");
    let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).expect(sql) };
    let roots = count(
        "SELECT (SELECT COUNT(*) FROM global_settings) + (SELECT COUNT(*) FROM cars)
         + (SELECT COUNT(*) FROM car_settings)",
    );
    let others = count(
        "SELECT (SELECT COUNT(*) FROM addresses) + (SELECT COUNT(*) FROM geofences)
         + (SELECT COUNT(*) FROM drives) + (SELECT COUNT(*) FROM positions)
         + (SELECT COUNT(*) FROM charging_processes) + (SELECT COUNT(*) FROM charges)
         + (SELECT COUNT(*) FROM states) + (SELECT COUNT(*) FROM updates)",
    );
    (roots, others)
}

#[test]
fn a_car_or_settings_change_reuses_every_month_chunk() {
    let temporary = tempdir().expect("temp dir");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
    let before = History {
        months: 2,
        positions_per_month: 250,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    // The car and the settings were updated a day later; no other row moved.
    let after = History {
        roots_updated_at_pg_us: 86_400_000_000,
        ..before
    };
    let head_one = build(
        &sealed_history(temporary.path(), "before", &before),
        &store,
        Uuid::from_u128(0xf1),
        1,
    );
    let mut head_two = build(
        &sealed_history(temporary.path(), "after", &after),
        &store,
        Uuid::from_u128(0xf2),
        2,
    );
    let roots_id = stable_pack_id(binding().vehicle_id, ROOTS_MONTH, Stream::Roots, 0);
    let old: HashSet<String> = digests(&head_one)
        .into_iter()
        .map(|(_, sha, _)| sha)
        .collect();
    let new = digests(&head_two);
    let month_chunks: Vec<&(Uuid, String, u64)> =
        new.iter().filter(|(id, _, _)| *id != roots_id).collect();
    let reused = month_chunks
        .iter()
        .filter(|(_, sha, _)| old.contains(sha))
        .count();
    eprintln!(
        "car and settings change: head two reuses {reused} of {} month chunks",
        month_chunks.len()
    );
    assert!(
        month_chunks.len() >= 2 * 4,
        "{} month chunks",
        month_chunks.len()
    );
    assert_eq!(reused, month_chunks.len(), "every month chunk is reused");

    // The one changed chunk is the roots chunk, first in manifest order.
    assert_eq!(new.len(), head_one.chunks.len());
    assert_eq!(head_one.chunks[0].metadata.pack_id, roots_id);
    assert_eq!(head_two.chunks[0].metadata.pack_id, roots_id);
    assert!(
        !old.contains(&new[0].1),
        "the roots chunk carries the change"
    );

    // The roots chunk holds the three root rows and nothing else; no other
    // chunk holds a root row.
    for (index, chunk) in head_two.chunks.iter().enumerate() {
        let (roots, others) = root_and_other_rows(
            chunk,
            &temporary.path().join(format!("chunk-{index}.sqlite")),
        );
        if index == 0 {
            assert_eq!((roots, others), (3, 0), "roots chunk");
        } else {
            assert_eq!(roots, 0, "chunk {index} repeats root rows");
            assert!(others > 0, "chunk {index} is empty");
        }
    }
    head_two
        .verify_handback_packs()
        .expect("root-less stable chunks pass the Hub's purpose check");
}

#[test]
fn the_same_rows_give_the_same_digests_in_separate_runs() {
    let history = History {
        months: 2,
        positions_per_month: 250,
        drives_per_month: 6,
        extra_day: false,
        roots_updated_at_pg_us: 0,
    };
    // Two independent runs: separate stages, stores and pack directories.
    let runs: Vec<Vec<(Uuid, String, u64)>> = [0xa7_u128, 0xb8]
        .into_iter()
        .map(|snapshot| {
            let temporary = tempdir().expect("temp dir");
            let store = HubStore::initialize(temporary.path().join("hub")).expect("store");
            let stage = sealed_history(temporary.path(), "stage", &history);
            let candidate = build(&stage, &store, Uuid::from_u128(snapshot), snapshot as u64);
            assert!(
                candidate
                    .chunks
                    .iter()
                    .all(|chunk| chunk.may_remove_unpublished_file()),
                "each run writes its own packs"
            );
            digests(&candidate)
        })
        .collect();
    assert_eq!(runs[0], runs[1]);
    assert!(runs[0].len() > 2 * 4);
}
