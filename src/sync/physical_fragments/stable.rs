// SPDX-License-Identifier: AGPL-3.0-only

//! Stable physical chunks (HUB-STABLE-CHUNKS): the same layout as the
//! head-bound writer, but every chunk is keyed by content and by calendar
//! month, so a head rotation reuses the packs of every month that did not
//! change and a phone downloads only the months that did.
//!
//! What makes a chunk stable:
//! - its bytes name no snapshot, ordinal or sequence (`chunk_scope`
//!   `stable_v1`); the signed manifest alone binds it to a head;
//! - its identity (`pack_id`) is derived from the vehicle, the UTC month,
//!   the table group and the part number inside that group, never from a
//!   head;
//! - rows of one month and table group are cut in primary-key order with the
//!   same size caps as the head-bound writer, so appending rows changes only
//!   the last part of that group and its month;
//! - the manifest lists chunks in (month, table group, part) order, which
//!   keeps the first-referrer ownership of addresses and geofences valid;
//! - the three root rows (global settings, car, car settings) live in one
//!   roots chunk, first in the manifest, and in no month chunk, so a car or
//!   settings update changes that one small chunk only.
//!
//! Table groups: drives (with the addresses and geofences they own),
//! charging processes (with their charges), positions, states and updates.
//! Each month holds the rows whose own date falls in it: a drive or charging
//! process by its start, a position by its date, a state or update by its
//! start. A charge follows its charging process.
//!
//! A month chunk whose inputs did not change since the last build is not
//! built again: [`StableChunkReuse`] names the stored pack those inputs gave.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

use super::*;
use crate::{db::StableChunkInput, protocol::Sha256Digest};

#[cfg(test)]
#[path = "stable_tests.rs"]
mod stable_tests;

/// A UTC calendar month, ordered chronologically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Month {
    year: i64,
    month: u8,
}

const MICROS_PER_DAY: i64 = 86_400_000_000;
/// Days from 1970-01-01 (Unix) to 2000-01-01 (the PostgreSQL epoch).
const PG_EPOCH_UNIX_DAYS: i64 = 10_957;

impl Month {
    /// The month a PostgreSQL timestamp (microseconds from 2000-01-01 UTC)
    /// falls in. Total over every i64, so out-of-range sentinels group too.
    fn of_pg_us(pg_us: i64) -> Self {
        let days = pg_us.div_euclid(MICROS_PER_DAY) + PG_EPOCH_UNIX_DAYS;
        let (year, month) = civil_month(days);
        Self { year, month }
    }

    fn label(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }
}

/// The (year, month) of a day count from 1970-01-01 in the proleptic
/// Gregorian calendar.
fn civil_month(unix_days: i64) -> (i64, u8) {
    let z = unix_days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u8)
}

/// The table groups of a month, in manifest order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Stream {
    /// The three root rows, and nothing else: always the first chunk.
    Roots,
    Drives,
    Charging,
    Positions,
    States,
    Updates,
}

impl Stream {
    const fn label(self) -> &'static str {
        match self {
            Self::Roots => "roots",
            Self::Drives => "drives",
            Self::Charging => "charging",
            Self::Positions => "positions",
            Self::States => "states",
            Self::Updates => "updates",
        }
    }
}

/// One chunk's place in the manifest: month, table group, part in the group.
type ChunkKey = (Month, Stream, u32);

const ROOTS_MONTH: Month = Month {
    year: i64::MIN,
    month: 0,
};

/// The chunk identity, independent of any head and of the chunk's content.
fn stable_pack_id(vehicle_id: Uuid, month: Month, stream: Stream, part: u32) -> Uuid {
    Uuid::new_v5(
        &vehicle_id,
        format!(
            "teslatlas-hub/schema-2.2/stable-chunk/{}/{}/{part}", // rename:keep
            if stream == Stream::Roots {
                "roots".to_owned()
            } else {
                month.label()
            },
            stream.label()
        )
        .as_bytes(),
    )
}

/// The month chunks of the vehicle's last stable build, by what each was built
/// from. An entry is only a hint: the pack it names is read in full before it
/// is taken, and a missing or damaged one is built again.
#[derive(Debug, Default)]
pub(crate) struct StableChunkReuse {
    content_dir: PathBuf,
    chunks: HashMap<Sha256Digest, StableChunkInput>,
}

impl StableChunkReuse {
    /// `content_dir` is the shared `packs/sha256` directory.
    pub(crate) fn new(content_dir: PathBuf, chunks: Vec<StableChunkInput>) -> Self {
        Self {
            content_dir,
            chunks: chunks.into_iter().map(|chunk| (chunk.input, chunk)).collect(),
        }
    }

    fn existing(
        &self,
        writer: &ProjectionPackWriter,
        request: &ProjectionPackRequestV2_2<'_>,
        input: Sha256Digest,
    ) -> Option<BuiltProjectionPack> {
        let chunk = self.chunks.get(&input)?;
        writer.existing_stable_physical_chunk_2_2(
            request,
            self.content_dir.join(format!("{}.sqlite.zst", chunk.sha256)),
            chunk.sha256,
            chunk.compressed_bytes,
            chunk.uncompressed_bytes,
        )
    }
}

struct StableFlusher<'a> {
    writer: &'a ProjectionPackWriter,
    reuse: &'a StableChunkReuse,
    inputs: Vec<StableChunkInput>,
    binding: &'a ProjectionBinding,
    snapshot_id: Uuid,
    sequence: SequenceRange,
    /// The month and table group the next flush belongs to.
    group: (Month, Stream),
    next_part: BTreeMap<(Month, Stream), u32>,
    built: Vec<(ChunkKey, BuiltProjectionPack)>,
}

impl ChunkFlush for StableFlusher<'_> {
    fn flush(
        &mut self,
        accumulator: &mut PhysicalChunkAccumulator,
    ) -> Result<(), SourceDbPhysicalFragmentError> {
        let profile_limits = ProtocolLimits::hub_sync_v1_1_3_schema_2_2();
        #[cfg(not(test))]
        let max_chunks = profile_limits.max_chunks;
        #[cfg(test)]
        let max_chunks = crate::sync::physical_publication::TEST_STABLE_CHUNK_LIMIT
            .with(std::cell::Cell::get)
            .unwrap_or(profile_limits.max_chunks);
        if self.built.len() >= max_chunks {
            return Err(SourceDbPhysicalFragmentError::TooManyChunks);
        }
        let (month, stream) = self.group;
        let part = self.next_part.entry((month, stream)).or_insert(0);
        let this_part = *part;
        *part = this_part
            .checked_add(1)
            .ok_or(SourceDbPhysicalFragmentError::TooManyChunks)?;
        let snapshot = accumulator.take_snapshot()?;
        let request = ProjectionPackRequestV2_2 {
            pack_id: stable_pack_id(self.binding.vehicle_id, month, stream, this_part),
            // Shape the transport metadata only; none of the three reaches
            // the pack bytes. The ordinal is final once the chunks are sorted.
            snapshot_id: self.snapshot_id,
            ordinal: 0,
            binding: self.binding.clone(),
            sequence: self.sequence,
            snapshot: &snapshot,
        };
        crate::platform::build_stop::HandbackBuildStop::check()
            .map_err(ProjectionPackError::Compress)?;
        // The one small roots chunk is always built: the car row holds a
        // plain float, whose text form does not tell every value apart.
        let input = match stream {
            Stream::Roots => None,
            _ => Some(self.writer.stable_chunk_input_digest(&request)?),
        };
        let existing = input.and_then(|input| self.reuse.existing(self.writer, &request, input));
        let built = match existing {
            Some(existing) => existing,
            None => self.writer.write_stable_physical_chunk_2_2(&request)?,
        };
        if built.metadata.compressed_bytes > profile_limits.max_compressed_pack_bytes {
            let mut rejected = vec![built];
            cleanup_chunks(&mut rejected);
            return Err(SourceDbPhysicalFragmentError::PackExceedsProfileLimit);
        }
        // The writer has verified these bytes against its own limits; only
        // another profile needs a second read.
        if self.writer.limits() != profile_limits
            && let Err(error) = built.verify_with_limits(profile_limits)
        {
            let mut rejected = vec![built];
            cleanup_chunks(&mut rejected);
            return Err(error.into());
        }
        if let Some(input) = input {
            self.inputs.push(StableChunkInput {
                input,
                sha256: built.metadata.sha256,
                compressed_bytes: built.metadata.compressed_bytes,
                uncompressed_bytes: built.metadata.uncompressed_bytes,
            });
        }
        self.built.push(((month, stream, this_part), built));
        Ok(())
    }
}

impl StableFlusher<'_> {
    fn flush_group(
        &mut self,
        group: (Month, Stream),
        accumulator: &mut PhysicalChunkAccumulator,
    ) -> Result<(), SourceDbPhysicalFragmentError> {
        if accumulator.payload_rows == 0 {
            return Ok(());
        }
        self.group = group;
        self.flush(accumulator)
    }

    fn cleanup(&mut self) {
        let mut packs: Vec<BuiltProjectionPack> =
            self.built.drain(..).map(|(_, pack)| pack).collect();
        cleanup_chunks(&mut packs);
    }
}

/// One accumulator per month for a table that is not ordered by date.
struct MonthlyStream {
    stream: Stream,
    open: BTreeMap<Month, PhysicalChunkAccumulator>,
}

impl MonthlyStream {
    fn new(stream: Stream) -> Self {
        Self {
            stream,
            open: BTreeMap::new(),
        }
    }

    fn push<T: Serialize>(
        &mut self,
        flusher: &mut StableFlusher<'_>,
        limits: SourceDbPhysicalFragmentLimits,
        month: Month,
        row: T,
        add: impl FnOnce(&mut ProjectionSnapshotV2_2, T),
    ) -> Result<(), SourceDbPhysicalFragmentError> {
        let bytes = serialized_bytes(&row)?;
        let accumulator = match self.open.entry(month) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(PhysicalChunkAccumulator::without_roots(limits)?)
            }
        };
        if accumulator.needs_flush(bytes, limits)? {
            flusher.group = (month, self.stream);
            flusher.flush(accumulator)?;
        }
        add(&mut accumulator.snapshot, row);
        accumulator.add_payload(bytes)
    }

    fn finish(self, flusher: &mut StableFlusher<'_>) -> Result<(), SourceDbPhysicalFragmentError> {
        for (month, mut accumulator) in self.open {
            flusher.flush_group((month, self.stream), &mut accumulator)?;
        }
        Ok(())
    }
}

enum DatedRow {
    Drive(crate::source_db_stage::SourceDbStageRow<SourceDbDrivePhysicalV2_2>),
    Charging(crate::source_db_stage::SourceDbStageRow<SourceDbChargingProcessPhysicalV2_2>),
}

/// Stream one sealed physical stage into stable month-keyed V3 chunks, then
/// sign exactly one manifest over them. The chunks' bytes depend only on
/// their rows, so two heads over the same rows share every pack.
pub fn write_staged_physical_stable_snapshot_v3(
    stage: &SourceDbStage,
    writer: &ProjectionPackWriter,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    sequence: SequenceRange,
    cursor_key: &CursorKey,
) -> Result<StagedPhysicalProjectionV3, SourceDbPhysicalFragmentError> {
    write_staged_physical_stable_snapshot_v3_with_limits(
        stage,
        writer,
        binding,
        snapshot_id,
        sequence,
        cursor_key,
        SourceDbPhysicalFragmentLimits::default(),
    )
}

pub fn write_staged_physical_stable_snapshot_v3_with_limits(
    stage: &SourceDbStage,
    writer: &ProjectionPackWriter,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    sequence: SequenceRange,
    cursor_key: &CursorKey,
    limits: SourceDbPhysicalFragmentLimits,
) -> Result<StagedPhysicalProjectionV3, SourceDbPhysicalFragmentError> {
    write_staged_physical_stable_snapshot_v3_with_reuse(
        stage,
        writer,
        binding,
        snapshot_id,
        sequence,
        cursor_key,
        limits,
        &StableChunkReuse::default(),
    )
}

/// As [`write_staged_physical_stable_snapshot_v3_with_limits`], taking each
/// month chunk `reuse` still holds instead of building it. The chunks and
/// their bytes are the same either way.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_staged_physical_stable_snapshot_v3_with_reuse(
    stage: &SourceDbStage,
    writer: &ProjectionPackWriter,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    sequence: SequenceRange,
    cursor_key: &CursorKey,
    limits: SourceDbPhysicalFragmentLimits,
    reuse: &StableChunkReuse,
) -> Result<StagedPhysicalProjectionV3, SourceDbPhysicalFragmentError> {
    let PhysicalStagePreflight {
        roots,
        relations,
        logical_source_rows,
        withheld,
    } = preflight_physical_stage(stage, &binding, snapshot_id, sequence, limits)?;
    let mut flusher = StableFlusher {
        writer,
        reuse,
        inputs: Vec::new(),
        binding: &binding,
        snapshot_id,
        sequence,
        group: (ROOTS_MONTH, Stream::Roots),
        next_part: BTreeMap::new(),
        built: Vec::new(),
    };
    if let Err(error) =
        stream_stable_groups(stage, &binding, limits, &roots, relations, &withheld, &mut flusher)
    {
        flusher.cleanup();
        return Err(error);
    }
    let inputs = std::mem::take(&mut flusher.inputs);
    let mut ordered = std::mem::take(&mut flusher.built);
    ordered.sort_by_key(|(key, _)| *key);
    let mut chunks = Vec::with_capacity(ordered.len());
    for (ordinal, (_, mut pack)) in ordered.into_iter().enumerate() {
        let ordinal = match u32::try_from(ordinal) {
            Ok(ordinal) => ordinal,
            Err(_) => {
                cleanup_chunks(&mut chunks);
                return Err(SourceDbPhysicalFragmentError::TooManyChunks);
            }
        };
        pack.metadata.ordinal = ordinal;
        chunks.push(pack);
    }
    let mut candidate = finish_signed_candidate(
        chunks,
        binding,
        snapshot_id,
        sequence,
        cursor_key,
        logical_source_rows,
    )?;
    candidate.stable_inputs = inputs;
    Ok(candidate)
}

fn stream_stable_groups(
    stage: &SourceDbStage,
    binding: &ProjectionBinding,
    limits: SourceDbPhysicalFragmentLimits,
    roots: &PhysicalRoots,
    relation_preflight: RelationPreflight,
    withheld: &WithheldOpenSessions,
    flusher: &mut StableFlusher<'_>,
) -> Result<(), SourceDbPhysicalFragmentError> {
    // Drives and charging processes own the address and geofence rows, and
    // an owner must come before any later referrer in manifest order. Both
    // tables are small, so read them whole and visit them in manifest order:
    // month, then drives before charging processes, then primary key.
    let mut dated: Vec<((Month, Stream, i32), DatedRow)> = Vec::new();
    for_each_page::<SourceDbDrivePhysicalV2_2, _>(stage, SourceDbStageTable::Drives, |row| {
        if withheld.drives.contains(&row.value.id) {
            return Ok(());
        }
        let month = Month::of_pg_us(row.value.start_date_pg_us);
        dated.push(((month, Stream::Drives, row.value.id), DatedRow::Drive(row)));
        Ok(())
    })?;
    for_each_page::<SourceDbChargingProcessPhysicalV2_2, _>(
        stage,
        SourceDbStageTable::ChargingProcesses,
        |row| {
            if withheld.charging_processes.contains(&row.value.id) {
                return Ok(());
            }
            let month = Month::of_pg_us(row.value.start_date_pg_us);
            dated.push((
                (month, Stream::Charging, row.value.id),
                DatedRow::Charging(row),
            ));
            Ok(())
        },
    )?;
    dated.sort_by_key(|(key, _)| *key);

    // The roots chunk comes first in manifest order and carries the three
    // root rows once for the whole head; no month chunk repeats them.
    let mut root_chunk = PhysicalChunkAccumulator::new(roots.clone(), limits)?;
    flusher.group = (ROOTS_MONTH, Stream::Roots);
    flusher.flush(&mut root_chunk)?;

    let mut accumulator = PhysicalChunkAccumulator::without_roots(limits)?;
    let mut emitted_address_ids = HashSet::with_capacity(relation_preflight.address_count);
    let mut emitted_geofence_ids = HashSet::with_capacity(relation_preflight.geofence_count);
    let mut current: Option<(Month, Stream)> = None;
    for ((month, stream, _), row) in dated {
        if current != Some((month, stream)) {
            if let Some(group) = current {
                flusher.flush_group(group, &mut accumulator)?;
            }
            current = Some((month, stream));
            flusher.group = (month, stream);
        }
        match row {
            DatedRow::Drive(row) => emit_drive(
                stage,
                binding,
                limits,
                &mut accumulator,
                &mut emitted_address_ids,
                &mut emitted_geofence_ids,
                flusher,
                row,
            )?,
            DatedRow::Charging(row) => emit_charging_process(
                stage,
                binding,
                limits,
                &mut accumulator,
                &mut emitted_address_ids,
                &mut emitted_geofence_ids,
                flusher,
                row,
            )?,
        }
    }
    if let Some(group) = current {
        flusher.flush_group(group, &mut accumulator)?;
    }
    if emitted_address_ids.len() != relation_preflight.address_count
        || emitted_geofence_ids.len() != relation_preflight.geofence_count
    {
        return Err(SourceDbPhysicalFragmentError::UnemittedRelationRows);
    }

    let mut positions = MonthlyStream::new(Stream::Positions);
    for_each_page::<SourceDbPositionPhysicalV2_2, _>(
        stage,
        SourceDbStageTable::Positions,
        |row| {
            require_source_id(row.source_id, i64::from(row.value.id), "positions")?;
            if i64::from(row.value.car_id) != binding.selected_car_id {
                return Err(SourceDbPhysicalFragmentError::SelectedCarMismatch);
            }
            if withheld.holds_position_of(&row.value) {
                return Ok(());
            }
            let month = Month::of_pg_us(row.value.date_pg_us);
            positions.push(flusher, limits, month, row.value.into(), |snapshot, row| {
                snapshot.positions.push(row);
            })
        },
    )?;
    positions.finish(flusher)?;

    let mut states = MonthlyStream::new(Stream::States);
    for_each_page::<SourceDbStatePhysicalV2_2, _>(stage, SourceDbStageTable::States, |row| {
        require_source_id(row.source_id, i64::from(row.value.id), "states")?;
        if i64::from(row.value.car_id) != binding.selected_car_id {
            return Err(SourceDbPhysicalFragmentError::SelectedCarMismatch);
        }
        let month = Month::of_pg_us(row.value.start_date_pg_us);
        states.push(flusher, limits, month, row.value.into(), |snapshot, row| {
            snapshot.states.push(row);
        })
    })?;
    states.finish(flusher)?;

    let mut updates = MonthlyStream::new(Stream::Updates);
    for_each_page::<SourceDbUpdatePhysicalV2_2, _>(stage, SourceDbStageTable::Updates, |row| {
        require_source_id(row.source_id, i64::from(row.value.id), "updates")?;
        if i64::from(row.value.car_id) != binding.selected_car_id {
            return Err(SourceDbPhysicalFragmentError::SelectedCarMismatch);
        }
        let month = Month::of_pg_us(row.value.start_date_pg_us);
        updates.push(flusher, limits, month, row.value.into(), |snapshot, row| {
            snapshot.updates.push(row);
        })
    })?;
    updates.finish(flusher)?;
    Ok(())
}
