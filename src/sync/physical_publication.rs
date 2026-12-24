// SPDX-License-Identifier: AGPL-3.0-only

//! Guarded publication of one complete sealed PhysicalV3 source stage.

use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    db::{
        HubStore, PendingPhysicalV3Admission, PhysicalV3PublicationBase,
        PhysicalV3PublicationState, PublicationGate, StoreError,
    },
    hub_pack::{ProjectionBinding, ProjectionPackError, ProjectionPackWriter},
    physical_fragments::{
        SourceDbPhysicalFragmentError, SourceDbPhysicalFragmentLimits, StableChunkReuse,
        write_staged_physical_stable_snapshot_v3_with_reuse,
        write_staged_physical_updates_snapshot_v3_with_limits,
    },
    platform::build_stop::HandbackBuildStop,
    protocol::{CursorKey, ProtocolLimits, SequenceRange, Sha256Digest},
    source_db_stage::{SourceDbStage, SourceDbStageError, SourceDbStageFormat},
};

const MAX_IJSON_INTEGER: u64 = 9_007_199_254_740_991;

#[cfg(test)]
thread_local! {
    /// Overrides whether this thread's publications build stable chunks.
    pub(crate) static TEST_STABLE_CHUNKS: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

/// Whether a publication also builds the hub-sync-v1@1.8.0 stable chunks of
/// its head beside the head-bound packs. Always in a product build. A unit
/// test opts in per thread, so the suites that count pack objects keep their
/// head-bound baseline.
pub(crate) fn stable_chunks_enabled() -> bool {
    #[cfg(test)]
    {
        TEST_STABLE_CHUNKS.with(std::cell::Cell::get).unwrap_or(false)
    }
    #[cfg(not(test))]
    {
        true
    }
}

/// The vehicle's month chunks a build may take over as they are. A list that
/// cannot be read only costs the time to build every chunk again.
fn stable_chunk_reuse(store: &HubStore, vehicle_id: Uuid) -> StableChunkReuse {
    if !stable_chunks_enabled() {
        return StableChunkReuse::default();
    }
    let chunks = store.physical_v3_stable_inputs(vehicle_id).unwrap_or_else(|error| {
        tracing::warn!(%error, "the inputs of the last stable chunks cannot be read; every chunk is built again");
        Vec::new()
    });
    StableChunkReuse::new(store.packs_dir().join("sha256"), chunks)
}

/// Build the stable chunks of a head from the stage its head-bound packs were
/// cut from. An ordinary publication can fall back to head-bound service.
/// A first import admitted one fragment at a time must finish both builds.
#[allow(clippy::too_many_arguments)]
fn build_stable_sidecar(
    stage: &SourceDbStage,
    writer: &ProjectionPackWriter,
    binding: &ProjectionBinding,
    snapshot_id: Uuid,
    sequence: SequenceRange,
    cursor_key: &CursorKey,
    fragment_limits: SourceDbPhysicalFragmentLimits,
    reuse: &StableChunkReuse,
    require_enabled_layouts: bool,
) -> Result<Option<PhysicalCandidate>, SourceDbPhysicalFragmentError> {
    if !stable_chunks_enabled() {
        return Ok(None);
    }
    let _phase = HandbackPhase::start(binding.vehicle_id, "stable_packs");
    match write_staged_physical_stable_snapshot_v3_with_reuse(
        stage,
        writer,
        binding.clone(),
        snapshot_id,
        sequence,
        cursor_key,
        fragment_limits,
        reuse,
    ) {
        Ok(stable) => Ok(Some(stable)),
        Err(error) if require_enabled_layouts => Err(error),
        Err(error) => {
            tracing::warn!(%error, vehicle_id = %binding.vehicle_id,
                "stable chunks are unavailable for this head; it is served head-bound only");
            Ok(None)
        }
    }
}

fn catalogue_stable_sidecar(
    store: &HubStore,
    gate: &PublicationGate,
    stable: &PhysicalCandidate,
    bound: &PhysicalCandidate,
) -> Result<(), StoreError> {
    let chunks = stable
        .chunks
        .iter()
        .map(|chunk| crate::db::StableChunk {
            ordinal: chunk.metadata.ordinal,
            sha256: chunk.metadata.sha256,
            compressed_bytes: chunk.metadata.compressed_bytes,
        })
        .collect::<Vec<_>>();
    store.record_physical_v3_stable_chunks(
        gate,
        stable.binding.vehicle_id,
        stable.manifest.snapshot_id,
        &chunks,
        &bound.manifest.chunks,
    )
}

/// Catalogue a stable build whose objects are in the shared pack tree. On a
/// refusal the objects this build created are removed (unless another row
/// names them) and the head is served head-bound only.
fn record_stable_sidecar(
    store: &HubStore,
    gate: &PublicationGate,
    stable: Option<PhysicalCandidate>,
    bound: &PhysicalCandidate,
) {
    let Some(mut stable) = stable else {
        return;
    };
    let recorded = catalogue_stable_sidecar(store, gate, &stable, bound);
    if let Err(error) = recorded {
        tracing::warn!(%error, vehicle_id = %stable.binding.vehicle_id,
            "stable chunks could not be catalogued; the head is served head-bound only");
        for chunk in &stable.chunks {
            if chunk.ownership() == crate::hub_pack::ProjectionPackOwnership::Created
                && let Err(error) = store.remove_unretained_pack(gate, chunk.metadata.sha256, &chunk.path)
            {
                tracing::warn!(%error, "uncatalogued stable chunk retained for gated reclaim");
            }
        }
    } else {
        record_stable_inputs(store, gate, &stable);
    }
    stable.retain_catalogued_objects();
}

/// Record what the catalogued chunks were built from, so the next head can take
/// over those of unchanged months. Without the record it builds every chunk.
fn record_stable_inputs(store: &HubStore, gate: &PublicationGate, stable: &PhysicalCandidate) {
    if let Err(error) = store.record_physical_v3_stable_inputs(
        gate,
        stable.binding.vehicle_id,
        stable.stable_inputs(),
    ) {
        tracing::warn!(%error, "the inputs of the stable chunks were not recorded; the next head builds every chunk");
    }
}

/// One phase's time within a [`HandbackRun`]: repeated work of the run (a
/// repair recovery walks the kept vehicles again) adds to the same entry.
struct PhaseTotal {
    vehicle_id: Option<Uuid>,
    phase: &'static str,
    elapsed: std::time::Duration,
    passes: u32,
}

thread_local! {
    static HANDBACK_RUN: std::cell::RefCell<Option<Vec<PhaseTotal>>> =
        const { std::cell::RefCell::new(None) };
}

/// PG-1: logs one line, "handback phase timing", with the `phase` name, its
/// `ms` duration, the `passes` it covers and, for a per-vehicle phase, its
/// `vehicle_id`. Only the clock is read; a phase that does not run logs
/// nothing.
fn emit_handback_phase(
    vehicle_id: Option<Uuid>,
    phase: &'static str,
    elapsed: std::time::Duration,
    passes: u32,
) {
    let ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    match vehicle_id {
        Some(vehicle_id) => {
            tracing::info!(%vehicle_id, %phase, ms, passes, "handback phase timing");
        }
        None => tracing::info!(%phase, ms, passes, "handback phase timing"),
    }
}

fn record_handback_phase(
    vehicle_id: Option<Uuid>,
    phase: &'static str,
    started: std::time::Instant,
) {
    let elapsed = started.elapsed();
    let absorbed = HANDBACK_RUN.with(|run| {
        let mut run = run.borrow_mut();
        let Some(totals) = run.as_mut() else {
            return false;
        };
        match totals.iter_mut().find(|total| total.vehicle_id == vehicle_id && total.phase == phase) {
            Some(total) => {
                total.elapsed += elapsed;
                total.passes += 1;
            }
            None => totals.push(PhaseTotal { vehicle_id, phase, elapsed, passes: 1 }),
        }
        true
    });
    if !absorbed {
        emit_handback_phase(vehicle_id, phase, elapsed, 1);
    }
}

/// One hand-back run (PG-1): the phases that finish while it lives add up per
/// vehicle and phase and are logged once, in the order they first finished,
/// when it drops. A run inside a run (the repair recovery's walk) joins the
/// outer one; phases outside any run log as they finish.
pub(crate) struct HandbackRun {
    owner: bool,
}

impl HandbackRun {
    pub(crate) fn start() -> Self {
        let owner = HANDBACK_RUN.with(|run| {
            let mut run = run.borrow_mut();
            if run.is_some() {
                return false;
            }
            *run = Some(Vec::new());
            true
        });
        Self { owner }
    }
}

impl Drop for HandbackRun {
    fn drop(&mut self) {
        if !self.owner {
            return;
        }
        let totals = HANDBACK_RUN.with(|run| run.borrow_mut().take()).unwrap_or_default();
        for total in totals {
            emit_handback_phase(total.vehicle_id, total.phase, total.elapsed, total.passes);
        }
    }
}

/// Runs `run` under a `tracing` subscriber and returns its result with the
/// PG-1 lines it logged: each is `(vehicle_id, phase, ms)` of a phase line
/// (`vehicle_id` empty for a run-level phase), or `("", "gate_held", ms)`
/// for the total gate-held line (tests).
#[cfg(test)]
pub(crate) fn capture_handback_timing<T>(
    run: impl FnOnce() -> T,
) -> (T, Vec<(String, String, u64)>) {
    let (result, text) = capture_handback_log(run);
    let field = |line: &str, name: &str| -> Option<String> {
        let start = line.find(&format!("{name}="))? + name.len() + 1;
        Some(line[start..].split_whitespace().next()?.to_owned())
    };
    let mut lines = Vec::new();
    for line in text.lines() {
        if line.contains("handback phase timing") {
            lines.push((
                field(line, "vehicle_id").unwrap_or_default(),
                field(line, "phase").expect("a phase"),
                field(line, "ms").expect("ms").parse().expect("ms is a number"),
            ));
        } else if line.contains("handback gate held") {
            lines.push((
                String::new(),
                "gate_held".to_owned(),
                field(line, "gate_held_ms").expect("ms").parse().expect("ms is a number"),
            ));
        }
    }
    (result, lines)
}

/// Runs `run` under a `tracing` subscriber and returns its result with the
/// text it logged at info level and above (tests).
#[cfg(test)]
pub(crate) fn capture_handback_log<T>(run: impl FnOnce() -> T) -> (T, String) {
    #[derive(Clone, Default)]
    struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("sink").extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let sink = Sink::default();
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::callsite::rebuild_interest_cache();
    let warm = sink.clone();
    let result = tracing::subscriber::with_default(subscriber, || {
        // Another test thread that logs a line for the first time while this
        // subscriber is the only one can register its callsite as disabled;
        // registering the phase callsites here, under this subscriber, first
        // keeps them enabled. The warm-up lines are dropped.
        emit_handback_phase(Some(Uuid::nil()), "warm_up", std::time::Duration::ZERO, 0);
        emit_handback_phase(None, "warm_up", std::time::Duration::ZERO, 0);
        warm.0.lock().expect("sink").clear();
        run()
    });
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("UTF-8 log");
    (result, text)
}

/// Times a phase from its creation to its drop (PG-1), so every way out of
/// the phase, a `?` and an early return included, logs it once.
/// A phase that outlasts the finalising interval also logs that it is still
/// running, so a long hand-back is distinguishable from a hang (G3).
pub(crate) struct HandbackPhase {
    vehicle_id: Option<Uuid>,
    phase: &'static str,
    started: std::time::Instant,
    _heartbeat: crate::source_db_progress::PhaseHeartbeat,
}

impl HandbackPhase {
    pub(crate) fn start(vehicle_id: Uuid, phase: &'static str) -> Self {
        Self {
            vehicle_id: Some(vehicle_id),
            phase,
            started: std::time::Instant::now(),
            _heartbeat: crate::source_db_progress::PhaseHeartbeat::start(Some(vehicle_id), phase),
        }
    }

    /// A phase of the whole run, with no vehicle.
    pub(crate) fn run_level(phase: &'static str) -> Self {
        Self {
            vehicle_id: None,
            phase,
            started: std::time::Instant::now(),
            _heartbeat: crate::source_db_progress::PhaseHeartbeat::start(None, phase),
        }
    }
}

impl Drop for HandbackPhase {
    fn drop(&mut self) {
        record_handback_phase(self.vehicle_id, self.phase, self.started);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalV3PublicationKind {
    FirstHead,
    Unchanged,
    Rotation,
    ResumedRotation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalV3Publication {
    pub kind: PhysicalV3PublicationKind,
    pub admission: PendingPhysicalV3Admission,
}

/// Consume one complete private stage and make its exact schema-2.2 snapshot
/// public. The stage is discarded after every outcome. A retry of the same
/// stage derives the same snapshot ID and either returns the public head or
/// finishes a rotation that committed before its activation became visible.
pub async fn publish_sealed_physical_v3_stage(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| SourceDbPhysicalPublicationError::Clock)?
        .as_millis();
    let now_ms = i64::try_from(now_ms).map_err(|_| SourceDbPhysicalPublicationError::Clock)?;
    let owned = crate::source_db_stage::OwnedSourceDbStage::new(stage);
    let gate = store.acquire_publication_gate().await?;
    publish_recorded_physical_v3_stage_reporting_month_with_clock(
        store,
        cursor_key,
        binding,
        owned.take(),
        &gate,
        now_ms,
        PublicationClock::Live,
        &|_| Ok(()),
    )
    .map(|(publication, _)| publication)
}

/// Where the predecessor's retention window starts.
///
/// `Injected` keeps the caller's `now_ms` for the whole publication, which is
/// what the expiry tests and any deterministic caller rely on. `Live` is for
/// callers whose `now_ms` is the wall clock sampled before the pack build:
/// the window then starts at commit time, so a long build does not shorten the
/// predecessor's 24 hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PublicationClock {
    #[cfg_attr(not(test), allow(dead_code))]
    Injected,
    Live,
}

impl PublicationClock {
    /// The retention start for a commit made now. Never earlier than the
    /// caller's own sample, so a backwards wall-clock step cannot shorten it.
    pub(crate) fn retention_start_ms(self, now_ms: i64, wall_clock_ms: impl FnOnce() -> Option<i64>) -> i64 {
        match self {
            Self::Injected => now_ms,
            Self::Live => wall_clock_ms().map_or(now_ms, |wall| wall.max(now_ms)),
        }
    }
}

fn wall_clock_ms() -> Option<i64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(elapsed.as_millis()).ok()
}

#[cfg(test)]
pub(crate) async fn publish_sealed_physical_v3_stage_at(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    now_ms: i64,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    let owned = crate::source_db_stage::OwnedSourceDbStage::new(stage);
    let gate = store.acquire_publication_gate().await?;
    publish_sealed_physical_v3_stage_with_gate_at(
        store,
        cursor_key,
        binding,
        owned.take(),
        &gate,
        now_ms,
    )
}

/// The normal importer already holds the publication gate from source capture
/// through both catalogues. Never release it or acquire it recursively here.
#[cfg(test)]
pub(crate) fn publish_sealed_physical_v3_stage_with_gate_at(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    gate: &PublicationGate,
    now_ms: i64,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    publish_recorded_physical_v3_stage_with_gate_at(
        store,
        cursor_key,
        binding,
        stage,
        gate,
        now_ms,
        &|_| Ok(()),
    )
}

/// As [`publish_sealed_physical_v3_stage_with_gate_at`], telling `record`
/// the head's snapshot id before anything is published (M03-T21: the
/// importer records a head it planned with the import seam).
#[cfg(test)]
pub(crate) fn publish_recorded_physical_v3_stage_with_gate_at(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    gate: &PublicationGate,
    now_ms: i64,
    record: &dyn Fn(Uuid) -> Result<(), StoreError>,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    publish_recorded_physical_v3_stage_reporting_month(
        store, cursor_key, binding, stage, gate, now_ms, record,
    )
    .map(|(publication, _)| publication)
}

#[cfg(test)]
thread_local! {
    /// Fails the next month preparation on this thread (M08-T19 tests).
    pub(crate) static FAIL_NEXT_PREPARATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// As [`publish_recorded_physical_v3_stage_with_gate_at`], also saying
/// whether the optional prepared month was made (M08-T19).
#[cfg(test)]
pub(crate) fn publish_recorded_physical_v3_stage_reporting_month(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    gate: &PublicationGate,
    now_ms: i64,
    record: &dyn Fn(Uuid) -> Result<(), StoreError>,
) -> Result<(PhysicalV3Publication, bool), SourceDbPhysicalPublicationError> {
    publish_recorded_physical_v3_stage_reporting_month_with_clock(
        store,
        cursor_key,
        binding,
        stage,
        gate,
        now_ms,
        PublicationClock::Injected,
        record,
    )
}

/// As [`publish_recorded_physical_v3_stage_reporting_month`] for a caller
/// whose `now_ms` is the wall clock: the predecessor's retention starts when
/// the successor commits, not when the build began.
pub(crate) fn publish_recorded_physical_v3_stage_reporting_month_live(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    gate: &PublicationGate,
    now_ms: i64,
    record: &dyn Fn(Uuid) -> Result<(), StoreError>,
) -> Result<(PhysicalV3Publication, bool), SourceDbPhysicalPublicationError> {
    publish_recorded_physical_v3_stage_reporting_month_with_clock(
        store,
        cursor_key,
        binding,
        stage,
        gate,
        now_ms,
        PublicationClock::Live,
        record,
    )
}

#[allow(clippy::too_many_arguments)]
fn publish_recorded_physical_v3_stage_reporting_month_with_clock(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: SourceDbStage,
    gate: &PublicationGate,
    now_ms: i64,
    clock: PublicationClock,
    record: &dyn Fn(Uuid) -> Result<(), StoreError>,
) -> Result<(PhysicalV3Publication, bool), SourceDbPhysicalPublicationError> {
    let mut prepared = false;
    let vehicle_id = binding.vehicle_id;
    let result = publish_sealed_physical_v3_stage_inner(
        store,
        cursor_key,
        binding,
        &stage,
        gate,
        now_ms,
        clock,
        SourceDbPhysicalFragmentLimits::default(),
        record,
    );
    if let Ok(publication) = &result {
        let _phase = HandbackPhase::start(vehicle_id, "prepared_month");
        match crate::sync::prepared_map::publish_selected_month(
            store,
            cursor_key,
            &stage,
            &publication.admission,
            now_ms,
        ) {
            Ok(()) => prepared = true,
            Err(error) => tracing::warn!(%error, vehicle_id = %publication.admission.vehicle_id,
                "optional prepared month is unavailable; local map generation remains authoritative"),
        }
    }
    use crate::runtime::development_event_log as dev;
    let mut event = dev::Event::new(
        dev::Kind::Publication,
        if result.is_ok() {
            dev::Outcome::Complete
        } else {
            dev::Outcome::Failed
        },
    );
    if let Ok(publication) = &result {
        event.target_sequence = Some(publication.admission.head_sequence);
        event.chunks = publication.admission.manifest.chunk_count as u64;
        event.rows = publication.admission.manifest.total_rows;
    }
    dev::record(event);
    // The outcome is the publication's: a stage file left behind changes
    // neither a served head nor the reason a head was not published.
    if let Err(error) = stage.discard() {
        tracing::warn!(%error, published = result.is_ok(), "the consumed physical stage could not be removed");
    }
    result.map(|publication| (publication, prepared))
}

#[derive(Debug)]
enum IntendedPublication {
    First,
    Rotate(Box<PendingPhysicalV3Admission>),
}

#[allow(clippy::too_many_arguments)]
fn publish_sealed_physical_v3_stage_inner(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: &SourceDbStage,
    publication_gate: &PublicationGate,
    now_ms: i64,
    clock: PublicationClock,
    fragment_limits: SourceDbPhysicalFragmentLimits,
    record: &dyn Fn(Uuid) -> Result<(), StoreError>,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    if stage.format()? != SourceDbStageFormat::PhysicalV3 {
        return Err(SourceDbPhysicalPublicationError::WrongStageFormat);
    }
    let digest_phase = HandbackPhase::start(binding.vehicle_id, "digest");
    let stage_digest = stage.sealed_content_digest()?;
    let mut snapshot_id = physical_v3_snapshot_id(stage_digest, &binding);
    record(snapshot_id)?;
    drop(digest_phase);
    let state_phase = HandbackPhase::start(binding.vehicle_id, "state");
    let PhysicalV3PublicationBase { state, intact } =
        store.physical_v3_publication_base_for_vehicle_at(binding.vehicle_id, now_ms)?;
    // Recover the already committed, fully verified successor before deciding
    // what to do with a fresh source snapshot. The source may have advanced
    // while the Hub was stopped; that must not strand the persisted head.
    let state = if let PhysicalV3PublicationState::Blocked { current, retained } = state {
        if binding.installation_id != current.installation_id
            || binding.account_id != current.account_id
            || binding.generation != current.manifest.generation
            || binding.selected_car_id != current.selected_car_id
        {
            return Err(crate::db::StoreError::PhysicalV3AdmissionInvalid.into());
        }
        let recovered = store.activate_pending_physical_v3_rotation_at(
            publication_gate,
            current.vehicle_id,
            &retained.admission.receipt_id,
            now_ms,
        )?;
        if recovered.snapshot_id == snapshot_id {
            return Ok(PhysicalV3Publication {
                kind: PhysicalV3PublicationKind::ResumedRotation,
                admission: recovered,
            });
        }
        PhysicalV3PublicationState::Public(recovered)
    } else {
        state
    };
    drop(state_phase);
    let (head_sequence, intended) = match state {
        PhysicalV3PublicationState::Empty => (1, IntendedPublication::First),
        PhysicalV3PublicationState::Public(current) if current.snapshot_id == snapshot_id => {
            if binding.installation_id != current.installation_id
                || binding.account_id != current.account_id
                || binding.generation != current.manifest.generation
                || binding.selected_car_id != current.selected_car_id
            {
                return Err(crate::db::StoreError::PhysicalV3AdmissionInvalid.into());
            }
            // The sealed full-table digest and binding select the same head,
            // and the state lookup has verified every persisted pack. Reuse
            // that exact receipt without another full-capacity reservation,
            // SQLite reconstruction or compression pass. The source digest
            // does not identify the projection code that produced this head,
            // so a sidecar cannot safely be added to an existing head here.
            // Only a head with a missing or damaged pack is built once more.
            if intact
                || restore_current_head(
                    store, cursor_key, &binding, stage, publication_gate, &current, fragment_limits,
                )?
            {
                return Ok(PhysicalV3Publication {
                    kind: PhysicalV3PublicationKind::Unchanged,
                    admission: current,
                });
            }
            let next = next_head_sequence(&current)?;
            snapshot_id = replacement_snapshot_id(snapshot_id, next);
            record(snapshot_id)?;
            (next, IntendedPublication::Rotate(Box::new(current)))
        }
        PhysicalV3PublicationState::Public(current) => {
            (next_head_sequence(&current)?, IntendedPublication::Rotate(Box::new(current)))
        }
        PhysicalV3PublicationState::Blocked { .. } => {
            return Err(SourceDbPhysicalPublicationError::DifferentBlockedRotation);
        }
    };

    let packs_phase = HandbackPhase::start(binding.vehicle_id, "packs");
    let stage_limits = stage.stats()?.limits;
    let reuse = stable_chunk_reuse(store, binding.vehicle_id);
    let (mut candidate, stable) = build_full_candidate(
        stage, store.packs_dir(), binding, snapshot_id, head_sequence, cursor_key, fragment_limits, &reuse,
    )?;
    if !intact {
        candidate.mark_replaces_damaged_head();
    }
    drop(packs_phase);
    record_stable_sidecar(store, publication_gate, stable, &candidate);

    match intended {
        IntendedPublication::First => {
            let _phase = HandbackPhase::start(candidate.binding.vehicle_id, "admission");
            let admission =
                store.stage_pending_physical_v3_admission(publication_gate, candidate)?;
            Ok(PhysicalV3Publication {
                kind: PhysicalV3PublicationKind::FirstHead,
                admission,
            })
        }
        IntendedPublication::Rotate(prior) => {
            let delta_phase = HandbackPhase::start(candidate.binding.vehicle_id, "delta");
            let delta = match crate::db::physical_v3_admission_from_manifest(
                &candidate.manifest,
                candidate.binding.selected_car_id,
            ) {
                // The changed set reads every prior pack, and one is damaged.
                Ok(_) if !intact => None,
                Ok(target) => {
                    match crate::sync::physical_delta_pack::prepare_changed_set_of_verified_heads(
                        &prior,
                        &target,
                        &candidate.binding,
                        cursor_key,
                        stage_digest,
                        store.packs_dir(),
                        stage_limits.minimum_free_bytes,
                    ) {
                        Ok(delta) => Some(delta),
                        Err(error) => {
                            tracing::warn!(%error, vehicle_id = %candidate.binding.vehicle_id,
                            "bounded physical changed set unavailable; signed full replacement remains available");
                            None
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, vehicle_id = %candidate.binding.vehicle_id,
                        "physical changed set candidate identity unavailable");
                    None
                }
            };
            drop(delta_phase);
            let mut event = dev_publication_choice(delta.is_some(), prior.head_sequence);
            event.target_sequence = Some(head_sequence);
            crate::runtime::development_event_log::record(event);
            let _phase = HandbackPhase::start(candidate.binding.vehicle_id, "admission");
            let admission = store.rotate_and_activate_physical_v3_admission_with_delta_at(
                publication_gate,
                candidate,
                delta,
                // The pack build is over: the predecessor's window starts now.
                clock.retention_start_ms(now_ms, wall_clock_ms),
            )?;
            Ok(PhysicalV3Publication {
                kind: PhysicalV3PublicationKind::Rotation,
                admission,
            })
        }
    }
}

fn next_head_sequence(
    current: &PendingPhysicalV3Admission,
) -> Result<u64, SourceDbPhysicalPublicationError> {
    current
        .head_sequence
        .checked_add(1)
        .filter(|sequence| *sequence <= MAX_IJSON_INTEGER)
        .ok_or(SourceDbPhysicalPublicationError::SequenceExhausted)
}

/// The snapshot id of a head that replaces a damaged one built from the same
/// rows by a program that cut them into other packs. A snapshot id names
/// exact packs to a client, so the replacement may not repeat it. The next
/// publication gives the head its ordinary id again.
fn replacement_snapshot_id(snapshot_id: Uuid, head_sequence: u64) -> Uuid {
    Uuid::new_v5(
        &snapshot_id,
        format!("tesatlas-hub/physical-v3-replacement/{head_sequence}").as_bytes(),
    )
}

/// Whether `full`, built from the same rows, is the current head pack for pack.
fn rebuilds_head(
    full: &PhysicalCandidate,
    current: &PendingPhysicalV3Admission,
) -> Result<bool, StoreError> {
    let rebuilt =
        crate::db::physical_v3_admission_from_manifest(&full.manifest, full.binding.selected_car_id)?;
    Ok(rebuilt == *current)
}

/// Read the current head's packs in full once they are back in place.
fn require_restored_head(
    store: &HubStore,
    current: &PendingPhysicalV3Admission,
) -> Result<(), StoreError> {
    match store.pending_physical_v3_admission_for_vehicle(current.vehicle_id)? {
        Some(stored) if stored == *current => Ok(()),
        _ => Err(StoreError::PhysicalV3AdmissionConflict),
    }
}

/// Build the current head again from its own rows and put its missing or
/// damaged pack files back, so clients keep the head they hold. `false`: this
/// program cuts the rows into other packs than the one that published the
/// head, so the head has to be replaced.
fn restore_current_head(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: &ProjectionBinding,
    stage: &SourceDbStage,
    gate: &PublicationGate,
    current: &PendingPhysicalV3Admission,
    fragment_limits: SourceDbPhysicalFragmentLimits,
) -> Result<bool, SourceDbPhysicalPublicationError> {
    let _phase = HandbackPhase::start(binding.vehicle_id, "packs");
    let (mut full, stable) = build_full_candidate(
        stage,
        store.packs_dir(),
        binding.clone(),
        current.snapshot_id,
        current.head_sequence,
        cursor_key,
        fragment_limits,
        &stable_chunk_reuse(store, binding.vehicle_id),
    )?;
    if !rebuilds_head(&full, current)? {
        return Ok(false);
    }
    // The catalogue names every one of these objects already.
    full.retain_catalogued_objects();
    record_stable_sidecar(store, gate, stable, &full);
    require_restored_head(store, current)?;
    Ok(true)
}

/// Builders without the caller's gate must defer shared-object cleanup if
/// the store is busy. Private staging and standalone fixture output have
/// no catalogue owner. An unreadable catalogue is never grounds to unlink.
pub(crate) fn cleanup_unpublished_builder_pack(path: &std::path::Path, digest: Sha256Digest) {
    let Some(root) = path.parent().and_then(std::path::Path::parent) else {
        return;
    };
    let Some(data_dir) = root.parent() else {
        return;
    };
    if root.file_name().is_some_and(|name| name == "packs") {
        match std::fs::symlink_metadata(data_dir.join("hub.sqlite")) {
            Ok(_) => {
                if let Ok(store) = HubStore::open_existing(data_dir)
                    && let Ok(gate) = store.try_acquire_publication_gate()
                    && let Err(error) = store.remove_unretained_pack(&gate, digest, path)
                {
                    tracing::warn!(%error, "unpublished pack retained for gated reclaim");
                }
                return;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return,
        }
    }
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "unpublished private pack could not be removed");
    }
}

type PhysicalCandidate = crate::sync::physical_fragments::StagedPhysicalProjectionV3;
type PhysicalDelta = crate::sync::physical_delta_pack::StagedPhysicalDelta;

enum HandbackHead {
    Unchanged(Box<PendingPhysicalV3Admission>),
    /// The current head with a missing or damaged pack, built again.
    Restored {
        current: Box<PendingPhysicalV3Admission>,
        full: Box<PhysicalCandidate>,
    },
    Blocked {
        snapshot_id: Uuid,
        predecessor: String,
    },
    New {
        full: Box<PhysicalCandidate>,
        delta: Option<Box<PhysicalDelta>>,
        prior_sequence: Option<u64>,
    },
}

/// A complete gate-free build. Only FINAL can move its immutable objects to
/// the shared namespace and make the receipt public.
pub(crate) struct BuiltHandbackHead {
    pub(crate) snapshot_id: Uuid,
    head: HandbackHead,
    /// The head's hub-sync-v1@1.8.0 stable chunks, built in the same private
    /// directory, for a new head or a current head that has none yet.
    stable: Option<Box<PhysicalCandidate>>,
}

pub(crate) fn build_handback_head(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: &SourceDbStage,
    scratch: &std::path::Path,
    now_ms: i64,
) -> Result<BuiltHandbackHead, SourceDbPhysicalPublicationError> {
    use SourceDbPhysicalPublicationError::BuildStopped;
    HandbackBuildStop::check().map_err(BuildStopped)?;
    if stage.format()? != SourceDbStageFormat::PhysicalV3 {
        return Err(SourceDbPhysicalPublicationError::WrongStageFormat);
    }
    let vehicle_id = binding.vehicle_id;
    let digest_phase = HandbackPhase::start(vehicle_id, "digest");
    let stage_digest = stage.sealed_content_digest()?;
    let mut snapshot_id = physical_v3_snapshot_id(stage_digest, &binding);
    drop(digest_phase);
    HandbackBuildStop::check().map_err(BuildStopped)?;
    let state_phase = HandbackPhase::start(vehicle_id, "state");
    let PhysicalV3PublicationBase { state, intact } =
        store.physical_v3_publication_base_for_vehicle_at(vehicle_id, now_ms)?;
    drop(state_phase);
    let reuse = stable_chunk_reuse(store, vehicle_id);
    let prior = match state {
        PhysicalV3PublicationState::Empty => None,
        PhysicalV3PublicationState::Public(current) if current.snapshot_id == snapshot_id => {
            if intact {
                return Ok(BuiltHandbackHead {
                    snapshot_id,
                    head: HandbackHead::Unchanged(Box::new(current)),
                    stable: None,
                });
            }
            let _phase = HandbackPhase::start(vehicle_id, "packs");
            let (mut full, stable) = build_full_candidate(
                stage,
                scratch,
                binding.clone(),
                snapshot_id,
                current.head_sequence,
                cursor_key,
                SourceDbPhysicalFragmentLimits::default(),
                &reuse,
            )?;
            if rebuilds_head(&full, &current)? {
                full.verify_handback_packs()?;
                return Ok(BuiltHandbackHead {
                    snapshot_id,
                    head: HandbackHead::Restored {
                        current: Box::new(current),
                        full: Box::new(full),
                    },
                    stable: stable.map(Box::new),
                });
            }
            snapshot_id = replacement_snapshot_id(snapshot_id, next_head_sequence(&current)?);
            Some(current)
        }
        PhysicalV3PublicationState::Public(current) => Some(current),
        PhysicalV3PublicationState::Blocked { current, retained } => {
            if binding.installation_id != current.installation_id
                || binding.account_id != current.account_id
                || binding.generation != current.manifest.generation
                || binding.selected_car_id != current.selected_car_id
            {
                return Err(StoreError::PhysicalV3AdmissionInvalid.into());
            }
            return Ok(BuiltHandbackHead {
                snapshot_id,
                head: HandbackHead::Blocked {
                    snapshot_id: current.snapshot_id,
                    predecessor: retained.admission.receipt_id,
                },
                stable: None,
            });
        }
    };
    let head_sequence = match &prior {
        None => 1,
        Some(prior) => next_head_sequence(prior)?,
    };
    let minimum_free = stage.stats()?.limits.minimum_free_bytes;
    let pack_phase = HandbackPhase::start(vehicle_id, "packs");
    let (mut full, stable) = build_full_candidate(
        stage,
        scratch,
        binding,
        snapshot_id,
        head_sequence,
        cursor_key,
        SourceDbPhysicalFragmentLimits::default(),
        &reuse,
    )?;
    full.verify_handback_packs()?;
    if !intact {
        full.mark_replaces_damaged_head();
    }
    drop(pack_phase);
    HandbackBuildStop::check().map_err(BuildStopped)?;
    // A changed set reads every prior pack; without one of them the complete
    // replacement goes out alone.
    let delta = if let Some(prior) = prior.as_ref().filter(|_| intact) {
        let _phase = HandbackPhase::start(vehicle_id, "delta");
        let built = (|| {
            // The delta reader uses one directory for both heads. Copy
            // the bounded prior bytes to avoid adding links to a published
            // object while a backup or reclaim may be inspecting it.
            for pack in &prior.manifest.chunks {
                use std::io::Read;
                use std::os::unix::fs::OpenOptionsExt;
                HandbackBuildStop::check()?;
                let path = format!("sha256/{}.sqlite.zst", pack.sha256);
                let candidate = scratch.join(&path);
                if candidate.is_file() {
                    continue;
                }
                let reserve = minimum_free.checked_add(pack.compressed_bytes)
                    .ok_or(crate::sync::physical_delta_pack::PhysicalDeltaPackError::Capacity)?;
                if crate::hub_pack::available_bytes(scratch)? < reserve {
                    return Err(crate::sync::physical_delta_pack::PhysicalDeltaPackError::Capacity);
                }
                let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
                let source = std::fs::OpenOptions::new().read(true)
                    .custom_flags(flags.bits() as i32).open(store.packs_dir().join(&path))?;
                if !source.metadata()?.is_file() {
                    return Err(std::io::Error::other("prior pack is not a regular file").into());
                }
                let mut file = std::fs::OpenOptions::new()
                    .create_new(true).write(true).mode(0o600).open(candidate)?;
                let copied = HandbackBuildStop::copy(
                    &mut source.take(pack.compressed_bytes + 1), &mut file,
                )?;
                if copied != pack.compressed_bytes {
                    return Err(std::io::Error::other("prior pack size changed during comparison").into());
                }
            }
            let target = crate::db::physical_v3_admission_from_manifest(
                &full.manifest, full.binding.selected_car_id,
            ).map_err(|_| crate::sync::physical_delta_pack::PhysicalDeltaPackError::MissingContext)?;
            crate::sync::physical_delta_pack::prepare_changed_set_of_verified_heads(
                prior, &target, &full.binding, cursor_key, stage_digest, scratch, minimum_free,
            )
        })();
        HandbackBuildStop::check().map_err(BuildStopped)?;
        match built {
            Ok(delta) => Some(Box::new(delta)),
            Err(error) => {
                tracing::warn!(%error, %vehicle_id, "bounded physical changed set unavailable; signed full replacement remains available");
                None
            }
        }
    } else {
        None
    };
    let prior_sequence = prior.as_ref().map(|prior| prior.head_sequence);
    Ok(BuiltHandbackHead {
        snapshot_id,
        head: HandbackHead::New {
            full: Box::new(full),
            delta,
            prior_sequence,
        },
        stable: stable.map(Box::new),
    })
}

impl BuiltHandbackHead {
    pub(crate) fn install_for_history_import(
        self,
        store: &HubStore,
        gate: &PublicationGate,
        now_ms: i64,
    ) -> Result<crate::db::PreparedHistoryPhysicalHead, SourceDbPhysicalPublicationError> {
        if let HandbackHead::New { full, .. } | HandbackHead::Restored { full, .. } = &self.head {
            install_stable_sidecar(store, gate, self.stable, full);
        }
        match self.head {
            HandbackHead::Unchanged(current) => Ok(crate::db::PreparedHistoryPhysicalHead::unchanged(*current)),
            HandbackHead::Restored { current, mut full } => {
                link_physical_head_objects(store, &mut full, None)?;
                require_restored_head(store, &current)?;
                Ok(crate::db::PreparedHistoryPhysicalHead::unchanged(*current))
            }
            HandbackHead::Blocked { .. } => Err(SourceDbPhysicalPublicationError::DifferentBlockedRotation),
            HandbackHead::New { mut full, mut delta, prior_sequence } => {
                link_physical_head_objects(store, &mut full, delta.as_deref_mut())?;
                Ok(store.prepare_history_physical_head(gate, &full, delta, prior_sequence, now_ms)?)
            }
        }
    }

    pub(crate) fn shared_names(&self) -> Vec<std::path::PathBuf> {
        let stable = self
            .stable
            .iter()
            .flat_map(|stable| stable.chunks.iter().map(|chunk| chunk.metadata.sha256));
        let HandbackHead::New { full, delta, .. } = &self.head else {
            return stable
                .map(|digest| format!("sha256/{digest}.sqlite.zst").into())
                .collect();
        };
        full.chunks
            .iter()
            .map(|chunk| chunk.metadata.sha256)
            .chain(
                delta
                    .iter()
                    .flat_map(|delta| delta.packs.iter().map(|pack| pack.sha256)),
            )
            .chain(stable)
            .map(|digest| format!("sha256/{digest}.sqlite.zst").into())
            .collect()
    }

    /// When the stored blocked rotation is unrelated to this candidate,
    /// recover it under the matched basis, then let the next attempt plan
    /// from the recovered head.
    pub(crate) fn recover_unrelated_rotation(
        &self,
        store: &HubStore,
        gate: &PublicationGate,
        vehicle_id: Uuid,
        now_ms: i64,
    ) -> Result<bool, StoreError> {
        if let HandbackHead::Blocked {
            snapshot_id,
            predecessor,
        } = &self.head
            && *snapshot_id != self.snapshot_id
        {
            store.activate_pending_physical_v3_rotation_at(
                gate,
                vehicle_id,
                predecessor,
                now_ms,
            )?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn publish(
        self,
        store: &HubStore,
        gate: &PublicationGate,
        vehicle_id: Uuid,
        now_ms: i64,
    ) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
        use PhysicalV3PublicationKind::*;
        if let HandbackHead::New { full, .. } | HandbackHead::Restored { full, .. } = &self.head {
            install_stable_sidecar(store, gate, self.stable, full);
        }
        let _phase = HandbackPhase::start(vehicle_id, "admission");
        let (kind, admission) = match self.head {
            HandbackHead::Unchanged(current) => (Unchanged, *current),
            HandbackHead::Restored { current, mut full } => {
                link_physical_head_objects(store, &mut full, None)?;
                require_restored_head(store, &current)?;
                (Unchanged, *current)
            }
            HandbackHead::Blocked { predecessor, .. } => (
                ResumedRotation,
                store.activate_pending_physical_v3_rotation_at(
                    gate,
                    vehicle_id,
                    &predecessor,
                    now_ms,
                )?,
            ),
            HandbackHead::New {
                mut full,
                mut delta,
                prior_sequence,
            } => {
                link_physical_head_objects(store, &mut full, delta.as_deref_mut())?;
                if let Some(prior_sequence) = prior_sequence {
                    let mut event = dev_publication_choice(delta.is_some(), prior_sequence);
                    event.target_sequence = Some(full.manifest.head_sequence);
                    crate::runtime::development_event_log::record(event);
                    (
                        Rotation,
                        store.rotate_and_activate_physical_v3_admission_with_delta_at(
                            gate,
                            *full,
                            delta.map(|delta| *delta),
                            now_ms,
                        )?,
                    )
                } else {
                    (
                        FirstHead,
                        store.stage_pending_physical_v3_admission(gate, *full)?,
                    )
                }
            }
        };
        Ok(PhysicalV3Publication { kind, admission })
    }
}

/// Install the durable immutable objects without changing the catalogue. The
/// caller holds the publication gate and records the names for the marker sweep.
fn link_physical_head_objects(
    store: &HubStore,
    full: &mut PhysicalCandidate,
    delta: Option<&mut PhysicalDelta>,
) -> Result<(), ProjectionPackError> {
    // The catalogue and the gated marker sweep own cleanup of shared paths.
    full.retain_catalogued_objects();
    let content = store.packs_dir().join("sha256");
    let link = || -> std::io::Result<()> {
        std::fs::create_dir_all(&content)?;
        if !std::fs::symlink_metadata(&content)?.is_dir() {
            return Err(std::io::Error::other("handback content path is not a directory"));
        }
        let mut linked = std::collections::HashSet::new();
        for chunk in &mut full.chunks {
            let target = content.join(format!("{}.sqlite.zst", chunk.metadata.sha256));
            if !linked.insert(chunk.metadata.sha256) || !install_handback_pack(chunk, &target)? {
                *chunk = chunk.clone();
            }
            chunk.path = target;
        }
        if let Some(delta) = delta {
            delta.retain_catalogued_objects();
            for pack in &mut delta.packs {
                let target = content.join(format!("{}.sqlite.zst", pack.sha256));
                pack.created = linked.insert(pack.sha256) && link_handback_object(&pack.path, &target)?;
                pack.path = target;
            }
        }
        std::fs::File::open(&content)?.sync_all()?;
        std::fs::File::open(store.packs_dir())?.sync_all()
    };
    link().map_err(|source| ProjectionPackError::Publish { path: content, source })
}

/// Move a handback build's stable chunks into the shared pack tree and
/// catalogue them. Optional like the build: a failure leaves the head served
/// head-bound only. The caller holds the publication gate.
fn install_stable_sidecar(
    store: &HubStore,
    gate: &PublicationGate,
    stable: Option<Box<PhysicalCandidate>>,
    bound: &PhysicalCandidate,
) {
    let Some(mut stable) = stable else {
        return;
    };
    stable.retain_catalogued_objects();
    let content = store.packs_dir().join("sha256");
    let link = |stable: &mut PhysicalCandidate| -> std::io::Result<()> {
        std::fs::create_dir_all(&content)?;
        if !std::fs::symlink_metadata(&content)?.is_dir() {
            return Err(std::io::Error::other("handback content path is not a directory"));
        }
        let mut linked = std::collections::HashSet::new();
        for chunk in &mut stable.chunks {
            let target = content.join(format!("{}.sqlite.zst", chunk.metadata.sha256));
            // A chunk taken over from an earlier build is in place already.
            if chunk.path == target {
                linked.insert(chunk.metadata.sha256);
                continue;
            }
            if !linked.insert(chunk.metadata.sha256) || !install_handback_pack(chunk, &target)? {
                *chunk = chunk.clone();
            }
            chunk.path = target;
        }
        std::fs::File::open(&content)?.sync_all()?;
        std::fs::File::open(store.packs_dir())?.sync_all()
    };
    match link(&mut stable) {
        Ok(()) => record_stable_sidecar(store, gate, Some(*stable), bound),
        Err(error) => {
            tracing::warn!(%error, vehicle_id = %stable.binding.vehicle_id,
                "stable chunks could not be installed; the head is served head-bound only");
        }
    }
}

/// Move a verified private pack to its content name. A file of that name that
/// does not hold the named bytes was damaged on disk, and is replaced in one
/// step. Returns whether this call created the name.
fn install_handback_pack(
    chunk: &crate::hub_pack::BuiltProjectionPack,
    target: &std::path::Path,
) -> std::io::Result<bool> {
    let pack = &chunk.metadata;
    match std::fs::hard_link(&chunk.path, target) {
        Ok(()) => {
            std::fs::remove_file(&chunk.path)?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let intact = crate::sync::physical_delta_pack::verified_immutable_pack(
                target,
                pack.compressed_bytes,
                pack.sha256,
                ProtocolLimits::hub_sync_v1_1_3_schema_2_2().max_compressed_pack_bytes,
            )
            .is_ok();
            if intact {
                std::fs::remove_file(&chunk.path)?;
            } else {
                std::fs::rename(&chunk.path, target)?;
                tracing::warn!(pack = %pack.sha256, "a damaged pack file was replaced with a verified copy");
            }
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

pub(crate) fn link_handback_object(
    source: &std::path::Path,
    target: &std::path::Path,
) -> std::io::Result<bool> {
    let created = match std::fs::hard_link(source, target) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
        Err(error) => return Err(error),
    };
    std::fs::remove_file(source)?;
    Ok(created)
}

#[allow(clippy::too_many_arguments)]
fn build_full_candidate(
    stage: &SourceDbStage,
    packs_dir: &std::path::Path,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    head_sequence: u64,
    cursor_key: &CursorKey,
    fragment_limits: SourceDbPhysicalFragmentLimits,
    reuse: &StableChunkReuse,
) -> Result<(PhysicalCandidate, Option<PhysicalCandidate>), SourceDbPhysicalPublicationError> {
    let stage_limits = stage.stats()?.limits;
    let writer =
        ProjectionPackWriter::with_limits(packs_dir, ProtocolLimits::hub_sync_v1_1_3_schema_2_2())
            .with_minimum_free_bytes(stage_limits.minimum_free_bytes);
    // The admission follows the history: the bytes the sealed stage really
    // holds, within the cap it was written under, not the cap itself. The
    // history rebuild's start check sizes the same admission from its
    // estimate of this stage.
    writer.ensure_full_snapshot_capacity_for_capture(
        stage.snapshot_capture_bytes()?,
        stage_limits.minimum_free_bytes,
    )?;
    emit_full_candidate(
        stage,
        &writer,
        binding,
        snapshot_id,
        head_sequence,
        cursor_key,
        fragment_limits,
        reuse,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_full_candidate(
    stage: &SourceDbStage,
    writer: &ProjectionPackWriter,
    binding: ProjectionBinding,
    snapshot_id: Uuid,
    head_sequence: u64,
    cursor_key: &CursorKey,
    fragment_limits: SourceDbPhysicalFragmentLimits,
    reuse: &StableChunkReuse,
    require_enabled_layouts: bool,
) -> Result<(PhysicalCandidate, Option<PhysicalCandidate>), SourceDbPhysicalPublicationError> {
    #[cfg(test)]
    crate::hub_pack::record_verification("stage-emit", stage.path().display(), true);
    let sequence = SequenceRange {
        from_exclusive: head_sequence,
        to_inclusive: head_sequence,
    };
    let withheld = crate::physical_fragments::withheld_open_sessions(stage)?;
    if !withheld.is_empty() {
        tracing::info!(
            vehicle_id = %binding.vehicle_id,
            drives = ?withheld.drives,
            charging_processes = ?withheld.charging_processes,
            "open sessions left out of the head; each reaches the App as a live root when it closes"
        );
    }
    let candidate = write_staged_physical_updates_snapshot_v3_with_limits(
        stage,
        writer,
        binding.clone(),
        snapshot_id,
        sequence,
        cursor_key,
        fragment_limits,
    )?;
    let stable = build_stable_sidecar(
        stage,
        writer,
        &binding,
        snapshot_id,
        sequence,
        cursor_key,
        fragment_limits,
        reuse,
        require_enabled_layouts,
    )?;
    Ok((candidate, stable))
}

/// Build the first history head without publishing it. The import finaliser
/// verifies these packs and admits their binding with the new compatibility base.
pub(crate) fn prepare_first_history_physical_head(
    store: &HubStore,
    cursor_key: &CursorKey,
    binding: ProjectionBinding,
    stage: &SourceDbStage,
    publication_gate: &PublicationGate,
) -> Result<PhysicalCandidate, SourceDbPhysicalPublicationError> {
    if stage.format()? != SourceDbStageFormat::PhysicalV3 {
        return Err(SourceDbPhysicalPublicationError::WrongStageFormat);
    }
    let snapshot_id = physical_v3_snapshot_id(stage.sealed_content_digest()?, &binding);
    let reuse = stable_chunk_reuse(store, binding.vehicle_id);
    let fragment_limits = SourceDbPhysicalFragmentLimits::default();
    match build_full_candidate(
        stage,
        store.packs_dir(),
        binding.clone(),
        snapshot_id,
        1,
        cursor_key,
        fragment_limits,
        &reuse,
    ) {
        Ok((candidate, stable)) => {
            record_stable_sidecar(store, publication_gate, stable, &candidate);
            return Ok(candidate);
        }
        // Only the whole-stage estimate can fail here as a top-level Pack
        // error. A failure during emission is a Fragment and must propagate.
        Err(SourceDbPhysicalPublicationError::Pack(
            ProjectionPackError::InsufficientFreeSpace { .. },
        )) => {}
        Err(error) => return Err(error),
    }

    // This is the first head of a direct history capture. There is no
    // predecessor or delta to build. Keep the same reserve as the capture
    // through every SQLite/compression pair, including the stable chunks.
    // A rebuild or a rotation still requires whole-snapshot admission.
    let floor = stage.stats()?.limits.minimum_free_bytes;
    let mut writer = ProjectionPackWriter::with_limits(
        store.packs_dir(),
        ProtocolLimits::hub_sync_v1_1_3_schema_2_2(),
    )
    .with_minimum_free_bytes(floor);
    writer.ensure_incremental_capture_capacity(floor)?;
    writer.track_physical_creations();
    let result = (|| {
        let (candidate, stable) = emit_full_candidate(
            stage,
            &writer,
            binding,
            snapshot_id,
            1,
            cursor_key,
            fragment_limits,
            &reuse,
            true,
        )?;
        if let Some(mut stable) = stable {
            catalogue_stable_sidecar(store, publication_gate, &stable, &candidate)?;
            record_stable_inputs(store, publication_gate, &stable);
            stable.retain_catalogued_objects();
        }
        Ok(candidate)
    })();
    if result.is_err() {
        // The normal drop path cannot re-acquire our publication gate.
        // Recheck catalogue and candidate ownership under this same gate.
        let created = writer.take_physical_creations();
        if let Err(error) = store.remove_unretained_packs(
            publication_gate,
            created
                .iter()
                .map(|(digest, path)| (*digest, path.as_path())),
        ) {
            tracing::warn!(%error, "unfinished first history packs retained for gated reclaim");
        }
    }
    result
}

pub(crate) fn physical_v3_snapshot_id(stage_digest: Sha256Digest, binding: &ProjectionBinding) -> Uuid {
    let mut digest = Sha256::new();
    digest.update(b"teslatlas-hub/hub-sync-v1/1.3.0/physical-v3-snapshot/v1\0"); // rename:keep
    digest.update(stage_digest.as_bytes());
    digest.update(binding.installation_id.as_bytes());
    digest.update(binding.account_id.as_bytes());
    digest.update(binding.vehicle_id.as_bytes());
    digest.update(binding.generation.to_be_bytes());
    digest.update(binding.selected_car_id.to_be_bytes());
    Uuid::new_v5(&Uuid::NAMESPACE_URL, &digest.finalize())
}

#[derive(Debug, Error)]
pub enum SourceDbPhysicalPublicationError {
    #[error("physical publication build stopped: {0}")]
    BuildStopped(#[source] std::io::Error),
    #[error("physical V3 publication requires a sealed physical-v3 stage")]
    WrongStageFormat,
    #[error("physical V3 publication sequence is exhausted")]
    SequenceExhausted,
    #[error("a different physical V3 rotation is already blocked awaiting activation")]
    DifferentBlockedRotation,
    #[error("the deterministic physical V3 candidate does not match its stored head")]
    DeterministicCandidateMismatch,
    #[error("the system clock cannot produce a valid publication timestamp")]
    Clock,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Stage(#[from] SourceDbStageError),
    #[error(transparent)]
    Fragment(#[from] SourceDbPhysicalFragmentError),
    #[error(transparent)]
    Pack(#[from] ProjectionPackError),
}

#[cfg(test)]
#[path = "physical_publication/tests.rs"]
mod tests;

fn dev_publication_choice(delta: bool, base: u64) -> crate::runtime::development_event_log::Event {
    use crate::runtime::development_event_log as dev;
    let mut event = dev::Event::new(
        dev::Kind::Publication,
        if delta {
            dev::Outcome::ChangedSet
        } else {
            dev::Outcome::FullReplacement
        },
    );
    event.base_sequence = Some(base);
    event
}

#[cfg(test)]
mod sync_physical_publication_display_tests {
    use super::*;
    use crate::runtime::name_test_support::{ErrorExample, assert_name_free, example};

    impl ErrorExample for SourceDbPhysicalPublicationError {
        fn error_example() -> Self {
            SourceDbPhysicalPublicationError::WrongStageFormat
        }
    }

    #[test]
    fn every_reachable_error_display_omits_the_source_project_name() {
        fn check_source_db_physical_publication_error(error: SourceDbPhysicalPublicationError) {
            match &error {
                SourceDbPhysicalPublicationError::BuildStopped(..) => (),
                SourceDbPhysicalPublicationError::WrongStageFormat => (),
                SourceDbPhysicalPublicationError::SequenceExhausted => (),
                SourceDbPhysicalPublicationError::DifferentBlockedRotation => (),
                SourceDbPhysicalPublicationError::DeterministicCandidateMismatch => (),
                SourceDbPhysicalPublicationError::Clock => (),
                SourceDbPhysicalPublicationError::Store(..) => (),
                SourceDbPhysicalPublicationError::Stage(..) => (),
                SourceDbPhysicalPublicationError::Fragment(..) => (),
                SourceDbPhysicalPublicationError::Pack(..) => (),
            }
            assert_name_free(&error);
        }
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::BuildStopped(
            std::io::Error::other("handback build stopped"),
        ));
        check_source_db_physical_publication_error(
            SourceDbPhysicalPublicationError::WrongStageFormat,
        );
        check_source_db_physical_publication_error(
            SourceDbPhysicalPublicationError::SequenceExhausted,
        );
        check_source_db_physical_publication_error(
            SourceDbPhysicalPublicationError::DifferentBlockedRotation,
        );
        check_source_db_physical_publication_error(
            SourceDbPhysicalPublicationError::DeterministicCandidateMismatch,
        );
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::Clock);
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::Store(
            example(),
        ));
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::Stage(
            example(),
        ));
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::Fragment(
            example(),
        ));
        check_source_db_physical_publication_error(SourceDbPhysicalPublicationError::Pack(
            example(),
        ));
    }
}
