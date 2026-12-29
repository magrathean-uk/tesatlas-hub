// SPDX-License-Identifier: AGPL-3.0-only

//! Issue #60: an import interrupted between its lineage commit and its
//! physical publication must not leave the two phone routes serving
//! different history. The import records a capture and an intent before it
//! commits; the commit makes it the vehicle's import revision, which refuses
//! the older physical head; a restart finishes the publication from the
//! capture alone. Each case stops at a durable boundary, drops everything
//! the run held in memory and resumes with only the store, the cursor key
//! and the publication gate: no source.

use std::path::Path;

use super::seam_physical_route::{PhysicalClient, history_stage, paired, publish_physical};
use super::seam_repair_packs::{capture_everything, client, hub_rows, window};
use super::*;

/// The schema-2.2 source facts of the selected car, as a direct capture
/// leaves them.
fn updates_source() -> DirectUpdatesSourceV2_2 {
    DirectUpdatesSourceV2_2 {
        postgres_snapshot_sha256: crate::updates_logical::hex_sha256(Uuid::new_v4().as_bytes()),
        schema: crate::source_db_reader::SourceDbSchemaInfo {
            observed_migration_version: crate::source_db_schema::MAX_VALIDATED_MIGRATION,
            observed_migration_count: crate::source_db_schema::SOURCE_DB_V4_MIGRATION_COUNT,
            minimum_supported_migration_version: crate::source_db_schema::MIN_SUPPORTED_MIGRATION,
            maximum_validated_migration_version: crate::source_db_schema::MAX_VALIDATED_MIGRATION,
            pinned_source_revision: crate::source_db_schema::SOURCE_DB_V4_SOURCE_REVISION,
            pinned_migration_set_sha256: crate::source_db_schema::SOURCE_DB_V4_MIGRATION_SET_SHA256,
            fingerprint: crate::updates_logical::hex_sha256(b"design-later-60-schema"),
        },
        global_settings: crate::source_db_projection::SourceDbSettingsPhysicalV2_2 {
            id: 1,
            unit_of_length: crate::hub_pack::ProjectionUnitOfLengthV2_2::Kilometers,
            unit_of_temperature: crate::hub_pack::ProjectionUnitOfTemperatureV2_2::Celsius,
            unit_of_pressure: crate::hub_pack::ProjectionUnitOfPressureV2_2::Bar,
            preferred_range: crate::hub_pack::ProjectionPreferredRangeV2_2::Rated,
            base_url: None,
            grafana_url: None,
            language: "en".into(),
            theme_mode: "system".into(),
            inserted_at_pg_us: 0,
            updated_at_pg_us: 0,
        },
        car: crate::source_db_projection::SourceDbCarPhysicalV2_2 {
            id: 1,
            eid: 88,
            vid: 99,
            vin: Some("5YJTESTVIN1234567".into()),
            name: Some("Road car".into()),
            model: Some("Model 3".into()),
            efficiency: Some(0.145),
            trim_badging: Some("74d".into()),
            marketing_name: Some("LR AWD".into()),
            exterior_color: Some("Pearl White".into()),
            wheel_type: Some("Apollo".into()),
            spoiler_type: Some("None".into()),
            display_priority: 0,
            inserted_at_pg_us: 0,
            updated_at_pg_us: 0,
            settings_id: 1,
        },
        car_settings: crate::source_db_projection::SourceDbCarSettingsPhysicalV2_2 {
            id: 1,
            suspend_min: 21,
            suspend_after_idle_min: 15,
            req_not_unlocked: false,
            free_supercharging: false,
            use_streaming_api: true,
            enabled: true,
            lfp_battery: false,
        },
        updates: Vec::new(),
    }
}

/// One import of `history` up to its lineage commit: the capture and its
/// intent first, then the planned successor. Returns the intent, the stage
/// the run still holds and the seam the commit proved.
pub(super) fn commit_captured_import(
    fixture: &Fixture,
    root: &Path,
    name: &str,
    history: &SourceDbHistory,
    at_ms: i64,
) -> (
    crate::db::ImportPublicationIntent,
    crate::source_db_stage::OwnedSourceDbStage,
    crate::import::source_db::seam::SeamPackPlan,
) {
    commit_captured_import_with_source(fixture, root, name, history, at_ms, &updates_source())
}

fn commit_captured_import_with_source(
    fixture: &Fixture,
    root: &Path,
    name: &str,
    history: &SourceDbHistory,
    at_ms: i64,
    updates: &DirectUpdatesSourceV2_2,
) -> (
    crate::db::ImportPublicationIntent,
    crate::source_db_stage::OwnedSourceDbStage,
    crate::import::source_db::seam::SeamPackPlan,
) {
    let projected = project_vehicle(history, CAR).expect("projection");
    let mut planned = plan(fixture, &projected);
    let run_id = begin_run(fixture, at_ms);
    let mut stage = history_stage(root, name, history);
    let intent = capture_import_publication(
        &fixture.store,
        &fixture.gate,
        run_id,
        &fixture.binding,
        stage.stage_mut(),
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        updates,
        None,
    )
    .expect("capture before the commit");
    let capture = capture_everything(fixture, run_id, &projected);
    publish_captured(fixture, &projected, run_id, capture, &mut planned).expect("lineage commit");
    (intent, stage, planned.seam.packs)
}

fn resume(fixture: &Fixture) -> Vec<(Uuid, ImportPublicationOutcome)> {
    resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate)
        .expect("resume")
}

fn capture_files(fixture: &Fixture) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(import_publication_dir(&fixture.store))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Runs `run` with the fixture's publication gate released (a backup or a
/// reclamation takes the gate itself), then takes the gate back.
fn with_gate_released<T>(fixture: Fixture, run: impl FnOnce(&HubStore) -> T) -> (Fixture, T) {
    let Fixture { _temporary, store, binding, car, gate, cursor_key } = fixture;
    drop(gate);
    let result = run(&store);
    let gate = store.try_acquire_publication_gate().expect("gate taken back");
    (Fixture { _temporary, store, binding, car, gate, cursor_key }, result)
}

/// The 1.4 client and the schema-2.1 lineage hold the same drives.
pub(super) fn assert_routes_agree(fixture: &Fixture, at: &str) {
    let env = paired(fixture);
    let physical = PhysicalClient::bootstrap(&env, fixture)
        .unwrap_or_else(|status| panic!("{at}: the 1.4 head is served, not {status}"));
    let lineage = client(fixture);
    assert_eq!(physical.mirror.drives, lineage.drives, "{at}: both routes hold one history");
}

#[test]
fn shutdown_budget_cancels_import_finalising_delta_and_start_resumes_it() {
    use crate::{
        collection::window::{
            CollectorSlot, EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater,
            WindowConfig, WindowController, WindowDeps,
        },
        runtime::{
            operator::authority::{SupervisorThread, publish_window_after_handback},
            shutdown::{ShutdownBudget, SystemMonotonic},
        },
        sync::physical_delta_compare::before_compare,
    };
    use std::{
        io::Write,
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        sync::{Arc, mpsc},
        time::Duration,
    };

    #[derive(Clone)]
    struct IdleCollector;

    impl CollectorSlot for IdleCollector {
        fn start(&mut self, _: i64) -> Result<(), String> {
            panic!("the closed window keeps the collector idle")
        }

        fn is_running(&mut self) -> bool {
            false
        }

        fn stop(&mut self) {}

        fn release_lease(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base publication")
        .expect("served base");
    let (intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    drop(stage);
    let vehicle = fixture.binding.vehicle_id;
    let committed = fixture.store.import_publication_intent(vehicle)
        .expect("read committed intent").expect("committed intent");
    assert!(committed.committed && committed.run_id == intent.run_id);
    let (fixture, ()) = with_gate_released(fixture, |store| {
        let data = store.database_path().parent().expect("store root").to_owned();
        let key = crate::legacy_owner_credentials::cursor_key_path(&data);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(key.parent().expect("secret directory"))
            .expect("secrets");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(key)
            .expect("fixture key")
            .write_all(&[41; 32])
            .expect("fixture key bytes");
        let (entered, comparison) = mpsc::channel();
        before_compare(vehicle, Box::new(move |connection| {
            entered.send(connection.get_interrupt_handle()).expect("delta entered");
            connection.query_row(
                "WITH RECURSIVE work(n) AS
                   (VALUES(0) UNION ALL SELECT n+1 FROM work WHERE n<1000000000)
                 SELECT sum(n) FROM work",
                [],
                |_| Ok(()),
            )
        }));
        let clock = Arc::new(ManualClock::new(T / 1000));
        let (controller, _) = WindowController::start(
            WindowConfig {
                dir: data.join("window"),
                claim_path: data.join("claim"),
                host_id: "shutdown-test".into(),
            },
            WindowDeps {
                gate: EgressGate::new(clock.clone()),
                clock,
                anchor: Arc::new(MemoryAnchor::new()),
                probe: Arc::new(ManualProbe::new(0.0)),
                handback: Arc::new(NoHighWater),
            },
        );
        let supervisor = SupervisorThread::spawn(Arc::new(controller), IdleCollector)
            .expect("service supervisor");
        let interrupt = comparison.recv_timeout(Duration::from_secs(15)).expect("delta BUILD");
        let budget = ShutdownBudget::new(
            Arc::new(SystemMonotonic::default()),
            Duration::from_secs(2),
            Duration::ZERO,
        );
        supervisor.stopper()(&budget);
        if let Err(timeout) = supervisor.stop_within(&budget) {
            interrupt.interrupt();
            panic!("{timeout}");
        }
        assert_eq!(store.import_publication_intent(vehicle).expect("saved intent"), Some(committed));
        assert_eq!(store.physical_v3_current_head_served(vehicle).expect("head"), Some(false));
        assert!(store.has_handback_candidates().expect("restart owns scratch"));
        publish_window_after_handback(&data);
        assert!(store.import_publication_intent(vehicle).expect("lookup").is_none());
        assert!(!store.has_handback_candidates().expect("cleanup"));
    });
    assert_routes_agree(&fixture, "after the restart");
    assert_eq!(client(&fixture).drives.len(), 4);
}

/// A history-only replacement stages both successors while its predecessor
/// remains live. A fault at the actual catalogue commit leaves both routes
/// on that predecessor, including after reopening the store.
#[test]
fn history_reimport_switches_both_routes_in_one_commit() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "atomic-base", &base_history()), None)
        .expect("base publication").expect("served base");
    assert_routes_agree(&fixture, "initial history");
    let vehicle = fixture.binding.vehicle_id;
    let previous = fixture.store.v2_head(vehicle).expect("head").expect("base");
    let physical = fixture.store.pending_physical_v3_control_admission_for_vehicle(vehicle)
        .expect("physical lookup").expect("physical base").snapshot_id;

    let mut fixture = fixture;
    for abort in [true, false] {
        let source = successor_history();
        let projected = project_vehicle(&source, CAR).expect("selected projection");
        let mut planned = plan(&fixture, &projected);
        let run_id = begin_run(&fixture, T + 3 * HOUR);
        let name = if abort { "atomic-aborted" } else { "atomic-successor" };
        let mut stage = history_stage(root.path(), name, &source);
        let updates = updates_source();
        let intent = capture_import_publication(
            &fixture.store, &fixture.gate, run_id, &fixture.binding, stage.stage_mut(),
            &projected.snapshot.drives, &projected.snapshot.charges, &updates,
            None,
        ).expect("captured import");
        let capture = capture_everything(&fixture, run_id, &projected);
        let mut input = HistoryCatchupInput {
            intent: &intent,
            legacy_head: previous,
            updates: &updates,
            drives: &projected.snapshot.drives,
            charges: &projected.snapshot.charges,
            stage: None,
            policy: CaptureCutoverPolicy::HistorySnapshot,
        };
        let fault = abort.then(|| inject(DurabilityFaultPoint::CatalogueBeforeCommit));
        let changed = publish_planned_direct_successor_to(
            &fixture.store, &fixture.gate, &fixture.cursor_key,
            PlannedSuccessorRun {
                run_id,
                source_id: fixture.binding.account_id,
                imported_at_ms: T + 3 * HOUR,
                base_snapshot_id: previous.0,
                minimum_free_bytes: 0,
                fingerprint: Sha256Digest::of_bytes(b"atomic-history-successor"),
                geofences: &[],
                materialised_car: &fixture.car,
                materialised_drives: &projected.snapshot.drives,
                materialised_charges: &projected.snapshot.charges,
                standalone_history: None,
                charge_sample_stage: None,
            },
            &fixture.binding, &fixture.car, capture, &mut planned, SuccessorTarget::Head(Some(&mut input)),
        );
        drop(fault);
        drop(stage);
        if abort {
            let error = changed.expect_err("the catalogue commit fault must abort publication");
            assert!(matches!(error, SourceDbImportError::Store(StoreError::CatalogueDurability(_))), "{error}");
            let Fixture { _temporary, store, binding, car, gate, cursor_key } = fixture;
            let data = store.database_path().parent().expect("store root").to_path_buf();
            drop(gate);
            drop(store);
            let store = HubStore::initialize(data).expect("reopen history after the failed commit");
            let gate = store.try_acquire_publication_gate().expect("reopened gate");
            fixture = Fixture { _temporary, store, binding, car, gate, cursor_key };
            assert_eq!(fixture.store.v2_head(vehicle).expect("old compatibility head"), Some(previous));
            assert_eq!(
                fixture.store.pending_physical_v3_control_admission_for_vehicle(vehicle)
                    .expect("old physical lookup").expect("old physical head").snapshot_id,
                physical,
            );
            assert_routes_agree(&fixture, "after the aborted commit and restart");
        } else {
            let applied = changed.expect("the next import commits");
            assert!(applied.history.is_some());
            assert!(applied.sequence > u64::try_from(previous.1).expect("non-negative sequence"));
            assert!(fixture.store.import_publication_intent(vehicle).expect("intent lookup").is_none());
            assert_eq!(client(&fixture).drives.len(), 4);
            assert_routes_agree(&fixture, "after the successful commit");
        }
    }
}

/// A rebuild told to stop while it computes ends before its next step: the
/// publication gate is free for the backup it gives way to, both heads stand
/// as they were, and nothing is left for a restart to finish.
#[test]
fn a_stopped_rebuild_ends_between_its_steps_and_publishes_nothing() {
    let stop = tokio_util::sync::CancellationToken::new();
    let policy = CaptureCutoverPolicy::HistoryRebuild { stop: &stop };
    policy.check().expect("a rebuild runs until it is told to stop");

    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "stopped-base", &base_history()), None)
        .expect("base head");
    let vehicle = fixture.binding.vehicle_id;
    let previous = fixture.store.v2_head(vehicle).expect("head lookup").expect("base head");
    let source = successor_history();
    let projected = project_vehicle(&source, CAR).expect("selected projection");
    let mut planned = plan(&fixture, &projected);
    let run_id = begin_run(&fixture, T + 3 * HOUR);
    let mut stage = history_stage(root.path(), "stopped", &source);
    let updates = updates_source();
    let intent = capture_import_publication(
        &fixture.store, &fixture.gate, run_id, &fixture.binding, stage.stage_mut(),
        &projected.snapshot.drives, &projected.snapshot.charges, &updates, None,
    )
    .expect("captured import");
    let capture = capture_everything(&fixture, run_id, &projected);
    let mut input = HistoryCatchupInput {
        intent: &intent,
        legacy_head: previous,
        updates: &updates,
        drives: &projected.snapshot.drives,
        charges: &projected.snapshot.charges,
        stage: None,
        policy,
    };
    stop.cancel();
    let stopped = publish_planned_direct_successor_to(
        &fixture.store, &fixture.gate, &fixture.cursor_key,
        PlannedSuccessorRun {
            run_id,
            source_id: fixture.binding.account_id,
            imported_at_ms: T + 3 * HOUR,
            base_snapshot_id: previous.0,
            minimum_free_bytes: 0,
            fingerprint: Sha256Digest::of_bytes(b"stopped-history-successor"),
            geofences: &[],
            materialised_car: &fixture.car,
            materialised_drives: &projected.snapshot.drives,
            materialised_charges: &projected.snapshot.charges,
            standalone_history: None,
            charge_sample_stage: None,
        },
        &fixture.binding, &fixture.car, capture, &mut planned, SuccessorTarget::Head(Some(&mut input)),
    );
    assert!(matches!(stopped, Err(SourceDbImportError::HistoryRefreshInterrupted)));
    fixture.store.abort_import_generation(run_id).expect("the run's guard");
    assert_eq!(fixture.store.v2_head(vehicle).expect("head lookup"), Some(previous));
    assert!(resume(&fixture).is_empty(), "no publication is pending");
    assert_routes_agree(&fixture, "after the stopped rebuild");
}

/// The issue's case without the seam and with unchanged coverage: a
/// successor with three more drives commits, the run ends before its
/// physical publication, and the reopened Hub refuses the older 1.4 head
/// instead of serving it beside the newer schema-2.1 lineage; the restart
/// then finishes schema 2.2 and the physical head from the capture, and
/// both routes serve the same drives. A second restart changes nothing.
#[test]
fn design_later_60_interrupted_reimport_serves_one_history_on_both_routes_after_restart() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    assert_routes_agree(&fixture, "before the re-import");

    let (intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    drop(stage);
    assert!(!fixture.store.import_seam_present(fixture.binding.vehicle_id).expect("seam"));
    assert_eq!(client(&fixture).drives.len(), 4, "the lineage committed the three new drives");
    let env = paired(&fixture);
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE),
        "the older 1.4 head is refused once the newer import committed"
    );
    assert!(
        fixture
            .store
            .import_publication_intent(fixture.binding.vehicle_id)
            .expect("intent")
            .is_some_and(|recorded| recorded.committed && recorded.run_id == intent.run_id)
    );

    let vehicle = fixture.binding.vehicle_id;
    let before_kept = fixture
        .store
        .physical_v3_kept(vehicle)
        .expect("kept before resume");
    let old_paths = kept_capture_paths(&fixture, &intent);
    let key = fixture.cursor_key.clone();
    let (fixture, ()) = with_gate_released(fixture, |store| {
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some("resume-built")));
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = resume_from_service(store, &key);
        }));
        assert!(crashed.is_err(), "crash after BUILD");
        assert!(store.has_handback_candidates().expect("crashed marker"));
        assert_eq!(
            store.physical_v3_kept(vehicle).expect("kept after crash"),
            before_kept
        );
        assert!(old_paths.iter().all(|path| !path.exists()));
    });

    let store = fixture.store.clone();
    let binding = fixture.binding.clone();
    let car = fixture.car.clone();
    let key = fixture.cursor_key.clone();
    let expected_kept = before_kept.clone();
    let second_run = std::rc::Rc::new(std::cell::RefCell::new(None));
    let observed = second_run.clone();
    AFTER_RESUME_BUILD.with(|hook| {
        hook.replace(Some(Box::new(move || {
            let gate = store
                .try_acquire_publication_gate()
                .expect("competing writer during BUILD");
            if let Some(second) = observed.borrow().as_ref() {
                assert_eq!(
                    store
                        .import_publication_intent(vehicle)
                        .expect("intent")
                        .as_ref(),
                    Some(second)
                );
                assert_eq!(
                    store.physical_v3_kept(vehicle).expect("kept before redo"),
                    expected_kept
                );
                assert!(
                    old_paths.iter().all(|path| !path.exists()),
                    "stale capture was never adopted"
                );
                return;
            }
            let temporary = crate::private_tempdir().expect("competing fixture");
            let competing = Fixture {
                _temporary: temporary,
                store: store.clone(),
                binding: binding.clone(),
                car: car.clone(),
                gate,
                cursor_key: key.clone(),
            };
            let root = crate::private_tempdir().expect("competing stage root");
            let mut history = successor_history();
            history
                .drives
                .push(source_drive(14, T + 4 * HOUR, T + 4 * HOUR + 10 * MINUTE));
            let (mut second, stage, _) =
                commit_captured_import(&competing, root.path(), "second", &history, T + 5 * HOUR);
            drop(stage);
            second.committed = true;
            observed.replace(Some(second));
        })))
    });
    let store = fixture.store.clone();
    let gate_checked = std::rc::Rc::new(std::cell::Cell::new(false));
    let checked = gate_checked.clone();
    ON_RESUME_FINAL.with(|hook| {
        hook.replace(Some(Box::new(move || {
            assert!(matches!(
                store.try_acquire_publication_gate(),
                Err(StoreError::PublicationGateBusy)
            ));
            checked.set(true);
        })))
    });
    let key = fixture.cursor_key.clone();
    let (fixture, outcomes) = with_gate_released(fixture, |store| resume_from_service(store, &key));
    AFTER_RESUME_BUILD.with(|hook| hook.replace(None));
    assert!(gate_checked.get(), "FINAL held the publication gate");
    let second = second_run.take().expect("the competing import committed");
    let revision = fixture
        .store
        .physical_v3_import_revision(vehicle)
        .expect("revision")
        .expect("current");
    assert_eq!(revision.run_id, second.run_id);
    assert_eq!(
        revision.kept,
        second
            .kept
            .archive
            .as_ref()
            .map(|archive| archive.generation)
    );
    let served = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(vehicle)
        .expect("head")
        .expect("served");
    assert_eq!(revision.head, Some(served.snapshot_id));
    assert_eq!(
        client(&fixture).drives.len(),
        5,
        "the newer history was served"
    );
    assert!(
        !fixture
            .store
            .has_handback_candidates()
            .expect("marker cleaned")
    );
    assert!(
        matches!(outcomes.as_slice(), [(vehicle, ImportPublicationOutcome::Finished(Some(_)))]
            if *vehicle == fixture.binding.vehicle_id),
        "{outcomes:?}"
    );
    assert_routes_agree(&fixture, "after the restart");
    assert!(
        production_updates_head(&fixture.store, fixture.binding.vehicle_id)
            .expect("schema-2.2 head")
            .is_some(),
        "schema 2.2 was finished from the capture"
    );
    assert_eq!(
        fixture.store.import_publication_intent(fixture.binding.vehicle_id).expect("intent"),
        None
    );
    assert!(capture_files(&fixture).is_empty(), "{:?}", capture_files(&fixture));
    assert!(resume(&fixture).is_empty(), "a second restart has nothing to finish");
    assert_routes_agree(&fixture, "after a second restart");
}

fn resume_from_service(store: &HubStore, key: &CursorKey) -> Vec<(Uuid, ImportPublicationOutcome)> {
    let packs = store.packs_dir();
    let lock = HandbackRunFile::open(packs.parent().expect("store root")).expect("run lock");
    let run = lock
        .try_acquire()
        .expect("try run lock")
        .expect("run lock held");
    let gate = store.try_acquire_publication_gate().expect("startup gate");
    store
        .sweep_dead_handback_candidates(&run, &gate, handback_clock_ms().expect("clock"))
        .expect("startup recovery");
    drop(gate);
    let stop = std::sync::Arc::default();
    let clock = HandbackGateClock::new(&stop);
    resume_import_publications_in_handback(store, key, &run, &clock).expect("resume")
}

#[test]
fn design_later_60_pg5_resume_unplannable_finishes_updates_and_adopts_capture() {
    for split in [false, true] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        let vehicle = fixture.binding.vehicle_id;
        let (intent, stage, _) =
            commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T);
        drop(stage);
        let start = T + 4 * HOUR;
        window(&fixture, 1, start, start + HOUR);
        hub_rows(
            &fixture,
            &[(i64::from(i32::MAX) + 1, start + MINUTE, start + 2 * MINUTE)],
            &[],
        );
        assert!(production_updates_head(&fixture.store, vehicle)
            .expect("updates head")
            .is_none());

        let (fixture, outcomes) = resume_after_interruption(fixture, split);
        let updates = production_updates_head(&fixture.store, vehicle).expect("updates head");
        assert!(updates.is_some(), "split={split}: schema 2.2 finished: {outcomes:?}");
        assert_eq!(outcomes, vec![(vehicle, ImportPublicationOutcome::Finished(None))]);
        assert_eq!(
            fixture.store.physical_v3_kept(vehicle).expect("kept"),
            Some(intent.kept)
        );
        assert_eq!(fixture.store.import_publication_intent(vehicle).expect("intent"), None);
        assert_eq!(
            fixture.store.physical_v3_current_snapshot_id(vehicle).expect("physical head"),
            None
        );
        assert!(capture_files(&fixture).is_empty());
    }
}

#[test]
fn design_later_60_pg5_resume_restates_finishes_updates_without_adopting_capture() {
    for split in [false, true] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        let vehicle = fixture.binding.vehicle_id;
        let mut history = base_history();
        history.drives.push(source_drive(14, T - 10 * MINUTE, T + 20 * MINUTE));
        history.positions.push(source_position(1401, Some(14), T - 5 * MINUTE));
        let (intent, stage, _) =
            commit_captured_import(&fixture, root.path(), "successor", &history, T - 30 * MINUTE);
        drop(stage);
        window(&fixture, 1, T, T + HOUR);
        let hub_drive = HUB_ID_BASE + 14;
        hub_rows(
            &fixture,
            &[(hub_drive, T + 5 * MINUTE, T + 30 * MINUTE)],
            &[(HUB_ID_BASE + 1401, hub_drive, T + 25 * MINUTE)],
        );
        assert!(production_updates_head(&fixture.store, vehicle)
            .expect("updates head")
            .is_none());

        let (fixture, outcomes) = resume_after_interruption(fixture, split);
        let updates = production_updates_head(&fixture.store, vehicle).expect("updates head");
        assert!(updates.is_some(), "split={split}: schema 2.2 finished: {outcomes:?}");
        assert!(
            matches!(outcomes.as_slice(), [(id, ImportPublicationOutcome::Refused(reason))]
                if *id == vehicle && reason.contains("restates an imported row")),
            "{outcomes:?}"
        );
        assert_eq!(fixture.store.physical_v3_kept(vehicle).expect("kept"), None);
        let pending = fixture.store.import_publication_intent(vehicle)
            .expect("intent")
            .expect("pending");
        assert!(pending.committed && pending.run_id == intent.run_id && pending.kept == intent.kept);
        assert_eq!(
            fixture.store.physical_v3_current_snapshot_id(vehicle).expect("physical head"),
            None
        );
    }
}

fn resume_after_interruption(
    fixture: Fixture,
    split: bool,
) -> (Fixture, Vec<(Uuid, ImportPublicationOutcome)>) {
    if split {
        let key = fixture.cursor_key.clone();
        with_gate_released(fixture, |store| resume_from_service(store, &key))
    } else {
        let outcomes = resume(&fixture);
        (fixture, outcomes)
    }
}

/// A run that ends after its capture but before its commit changed no
/// route: the older head keeps being served, and the restart drops the
/// intent and its capture.
#[test]
fn design_later_60_interruption_before_the_commit_drops_the_capture_and_keeps_the_head() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let history = successor_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let run_id = begin_run(&fixture, T + 3 * HOUR);
    let mut stage = history_stage(root.path(), "uncommitted", &history);
    capture_import_publication(
        &fixture.store,
        &fixture.gate,
        run_id,
        &fixture.binding,
        stage.stage_mut(),
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        &updates_source(),
        None,
    )
    .expect("capture");
    drop(stage);
    assert!(!capture_files(&fixture).is_empty());
    assert_routes_agree(&fixture, "an uncommitted capture changes no route");

    assert_eq!(
        resume(&fixture),
        vec![(fixture.binding.vehicle_id, ImportPublicationOutcome::Abandoned)]
    );
    assert_eq!(
        fixture.store.import_publication_intent(fixture.binding.vehicle_id).expect("intent"),
        None
    );
    assert!(capture_files(&fixture).is_empty(), "{:?}", capture_files(&fixture));
    assert_routes_agree(&fixture, "after the restart");

    // An aborted generation takes its uncommitted intent with it.
    let run_id = begin_run(&fixture, T + 4 * HOUR);
    let mut stage = history_stage(root.path(), "aborted", &history);
    capture_import_publication(
        &fixture.store,
        &fixture.gate,
        run_id,
        &fixture.binding,
        stage.stage_mut(),
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        &updates_source(),
        None,
    )
    .expect("capture");
    fixture.store.abort_import_generation(run_id).expect("abort");
    assert_eq!(
        fixture.store.import_publication_intent(fixture.binding.vehicle_id).expect("intent"),
        None
    );
}

/// A committed capture from the previous reviewed source cannot be published
/// after an upgrade. A fresh capture restores both routes and can be resumed twice.
#[test]
fn design_later_60_previous_pin_capture_is_refused_and_current_capture_recovers() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let history = successor_history();
    let previous = crate::source_db_schema::V4_5_REVIEWED_SOURCE_SET;
    let mut updates = updates_source();
    updates.schema.observed_migration_version = previous.newest_migration;
    updates.schema.observed_migration_count = previous.migration_count;
    updates.schema.minimum_supported_migration_version = previous.newest_migration;
    updates.schema.maximum_validated_migration_version = previous.newest_migration;
    updates.schema.pinned_source_revision = previous.source_revision;
    updates.schema.pinned_migration_set_sha256 = previous.migration_set_sha256;
    updates.schema.fingerprint = crate::updates_logical::hex_sha256(b"synthetic-v4-5-schema");
    let (intent, stage, _) = commit_captured_import_with_source(
        &fixture, root.path(), "previous-pin", &history, T + 3 * HOUR, &updates,
    );
    drop(stage);

    let Fixture { _temporary, store, binding, car, gate, cursor_key } = fixture;
    drop(gate);
    drop(store);
    let store = HubStore::initialize(_temporary.path()).expect("reopen store after upgrade");
    let gate = store.try_acquire_publication_gate().expect("reopened gate");
    let fixture = Fixture { _temporary, store, binding, car, gate, cursor_key };
    let vehicle = fixture.binding.vehicle_id;
    let updates_before = production_updates_head(&fixture.store, vehicle).expect("updates head");
    let physical_before = fixture.store.physical_v3_current_snapshot_id(vehicle).expect("physical head");
    let outcomes = resume(&fixture);
    let [(refused_vehicle, ImportPublicationOutcome::Refused(reason))] = outcomes.as_slice() else {
        panic!("the previous capture is refused: {outcomes:?}");
    };
    assert_eq!(*refused_vehicle, vehicle);
    assert!(reason.contains("capture was made under another reviewed source"), "{reason}");
    assert_eq!(production_updates_head(&fixture.store, vehicle).expect("updates head"), updates_before);
    assert_eq!(fixture.store.physical_v3_current_snapshot_id(vehicle).expect("physical head"), physical_before);
    assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("head served"), Some(false));
    let env = paired(&fixture);
    assert_eq!(PhysicalClient::bootstrap(&env, &fixture).err(), Some(axum::http::StatusCode::NOT_ACCEPTABLE));
    assert!(fixture.store.import_publication_intent(vehicle).expect("intent")
        .is_some_and(|pending| pending.committed && pending.run_id == intent.run_id));

    let (intent, stage, seam) =
        commit_captured_import(&fixture, root.path(), "current-pin", &history, T + 4 * HOUR);
    finish_import_physical(
        &fixture.store, &fixture.cursor_key, &fixture.gate, &intent, Some(stage), Some(&seam),
    )
    .expect("current publication")
    .expect("physical head");
    assert_routes_agree(&fixture, "after the current capture");
    assert!(resume(&fixture).is_empty(), "the completed publication has no pending work");
    let drives_before_repeat = client(&fixture).drives;
    let (intent, stage, seam) =
        commit_captured_import(&fixture, root.path(), "current-repeat", &history, T + 5 * HOUR);
    finish_import_physical(
        &fixture.store, &fixture.cursor_key, &fixture.gate, &intent, Some(stage), Some(&seam),
    )
    .expect("repeat publication");
    assert_eq!(client(&fixture).drives, drives_before_repeat, "the repeat adds no drives");
    assert_routes_agree(&fixture, "after the repeated capture");
    assert!(resume(&fixture).is_empty(), "the repeat leaves nothing to resume");
}

/// A missing or damaged capture is refused clearly at the restart: the
/// older head stays refused rather than served as current, and the next
/// import, which records its own capture, publishes a coherent head.
#[test]
fn design_later_60_missing_or_damaged_capture_is_a_clear_recoverable_refusal() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let history = successor_history();
    let (intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &history, T + 3 * HOUR);
    drop(stage);
    let generation = intent.kept.archive.as_ref().expect("archive").generation;
    let updates = import_publication_dir(&fixture.store)
        .join(import_publication_updates_name(fixture.binding.vehicle_id, generation));
    std::fs::write(&updates, b"{}").expect("damage the capture");

    let outcomes = resume(&fixture);
    let [(_, ImportPublicationOutcome::Refused(reason))] = outcomes.as_slice() else {
        panic!("a damaged capture is refused: {outcomes:?}");
    };
    assert!(reason.contains("schema-2.2 facts differ"), "{reason}");
    let env = paired(&fixture);
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE),
        "the older head is not served after the refusal"
    );
    std::fs::remove_file(&updates).expect("lose the capture");
    let outcomes = resume(&fixture);
    let [(_, ImportPublicationOutcome::Refused(reason))] = outcomes.as_slice() else {
        panic!("a missing capture is refused: {outcomes:?}");
    };
    assert!(reason.contains("updates.json"), "{reason}");

    // The next import supersedes the refused intent with its own capture.
    let (intent, stage, seam) =
        commit_captured_import(&fixture, root.path(), "recovery", &history, T + 4 * HOUR);
    finish_import_physical(
        &fixture.store,
        &fixture.cursor_key,
        &fixture.gate,
        &intent,
        Some(stage),
        Some(&seam),
    )
    .expect("publication")
    .expect("physical head");
    assert_routes_agree(&fixture, "after the recovering import");
    assert!(resume(&fixture).is_empty());
}

/// With the seam (a window collected before the re-import), the run ends
/// after the kept record names the capture, or after the head is published
/// but before the intent is cleared: each restart finishes idempotently and
/// both routes agree; the later handback plans the adopted base.
#[test]
fn design_later_60_seam_interruptions_after_adoption_and_publication_resume_idempotently() {
    for point in ["adopted", "published"] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
            .expect("base head")
            .expect("served base");
        collect(&fixture);
        let history = successor_history();
        let (intent, stage, seam) =
            commit_captured_import(&fixture, root.path(), point, &history, T + 3 * HOUR);
        assert!(fixture.store.import_seam_present(fixture.binding.vehicle_id).expect("seam"));
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some(point)));
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            finish_import_physical(
                &fixture.store,
                &fixture.cursor_key,
                &fixture.gate,
                &intent,
                Some(stage),
                Some(&seam),
            )
        }));
        assert!(crashed.is_err(), "{point}: the run ended at the boundary");
        assert!(
            fixture.store.import_publication_intent(fixture.binding.vehicle_id).expect("intent").is_some(),
            "{point}: the intent survives the interruption"
        );
        let outcomes = resume(&fixture);
        assert!(
            matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
            "{point}: {outcomes:?}"
        );
        assert_routes_agree(&fixture, point);
        assert!(resume(&fixture).is_empty(), "{point}");
        let revision = fixture
            .store
            .physical_v3_import_revision(fixture.binding.vehicle_id)
            .expect("revision")
            .expect("recorded");
        assert_eq!(revision.run_id, intent.run_id);
        assert_eq!(
            revision.kept,
            intent.kept.archive.as_ref().map(|archive| archive.generation),
            "{point}: the adopted capture is the kept base"
        );
        assert_eq!(
            publish_physical_after_handback(&fixture.store, &fixture.cursor_key, &fixture.gate)
                .expect("handback"),
            vec![(fixture.binding.vehicle_id, HandbackPhysicalOutcome::Current)],
            "{point}: the handback finds the import's head current"
        );
    }
}

/// Review finding 1: a backup taken after a final import committed but
/// before its publication finished would carry the intent and the revision
/// without the capture, so the restored Hub could never finish it. Both
/// formats share the refusal at `begin_backup_snapshot`, under the gate,
/// naming the vehicle; once the restart finishes the publication the backup
/// goes ahead.
#[test]
fn design_later_60_backup_waits_for_a_pending_import_publication() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let (_, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    drop(stage);
    let vehicle = fixture.binding.vehicle_id.to_string();
    let outside = crate::private_tempdir().expect("backup root");
    let refused = outside.path().join("refused");
    let (fixture, errors) = with_gate_released(fixture, |store| {
        [
            store.begin_backup_snapshot().err().map(|error| error.to_string()),
            crate::data_recovery::create_data_backup(store, &refused)
                .err()
                .map(|error| error.to_string()),
        ]
    });
    for error in errors {
        let error = error.expect("the backup waits for the publication");
        assert!(error.contains(&vehicle), "{error}");
        assert!(error.contains("finishes the publication locally"), "{error}");
    }
    assert!(!refused.exists(), "nothing is published");

    assert!(
        matches!(resume(&fixture).as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
        "the restart finishes the publication"
    );
    let finished = outside.path().join("finished");
    let (_fixture, created) = with_gate_released(fixture, |store| {
        crate::data_recovery::create_data_backup(store, &finished).map(|_| ())
    });
    created.expect("the backup goes ahead once the publication finished");
}

/// Runs `finish_import_physical` for `intent` until the simulated crash at
/// `point`.
fn finish_until_crash(
    fixture: &Fixture,
    intent: &crate::db::ImportPublicationIntent,
    stage: crate::source_db_stage::OwnedSourceDbStage,
    point: &'static str,
) {
    IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some(point)));
    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        finish_import_physical(
            &fixture.store,
            &fixture.cursor_key,
            &fixture.gate,
            intent,
            Some(stage),
            None,
        )
    }));
    assert!(crashed.is_err(), "the run ended at {point}");
}

/// The capture's archive and source sessions in the kept directory.
fn kept_capture_paths(
    fixture: &Fixture,
    intent: &crate::db::ImportPublicationIntent,
) -> [std::path::PathBuf; 2] {
    let vehicle = fixture.binding.vehicle_id;
    let generation = intent.kept.archive.as_ref().expect("archive").generation;
    let kept = physical_kept_dir(&fixture.store);
    [
        kept.join(kept_archive_name(vehicle, generation)),
        kept.join(kept_generation_source_name(vehicle, generation)),
    ]
}

/// Review finding 2: the run ends after its capture was moved into the kept
/// directory but before the kept swap names it. Neither `storage-census
/// --reclaim` nor the kept-base pruning a hand-back or a conversion runs may
/// unlink it: the pending intent holds it, and the restart finishes the
/// publication from it.
#[test]
fn design_later_60_reclaim_and_kept_sweeps_hold_a_capture_moved_before_its_swap() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let (intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    finish_until_crash(&fixture, &intent, stage, "moved");
    let moved = kept_capture_paths(&fixture, &intent);
    assert!(moved.iter().all(|path| path.is_file()), "both files were moved");
    assert_eq!(fixture.store.physical_v3_kept(fixture.binding.vehicle_id).expect("kept"), None);

    let (fixture, reclaimed) = with_gate_released(fixture, |store| store.reclaim_storage());
    let report = reclaimed.expect("reclaim");
    assert!(report.before.import_bases.files >= 2, "{report:?}");
    forget_physical_kept(&fixture.store, &fixture.gate, fixture.binding.vehicle_id)
        .expect("kept-base pruning");
    remove_superseded_kept_files(&fixture.store, fixture.binding.vehicle_id, None);
    assert!(moved.iter().all(|path| path.is_file()), "the held capture survived every sweep");

    let outcomes = resume(&fixture);
    assert!(
        matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
        "{outcomes:?}"
    );
    assert_routes_agree(&fixture, "after the restart");
}

/// Review finding 5: a first import ends after its capture became the kept
/// base but before any physical head exists, and the restart's publication
/// is refused for a reason that passes (here its schema-2.2 facts are
/// briefly out of reach). The hand-back after it must not prune the kept
/// base the pending intent needs; once the reason passes, the next restart
/// finishes the publication.
#[test]
fn design_later_60_handback_keeps_the_adopted_capture_of_a_pending_first_head() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    let (intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "first", &successor_history(), T + 3 * HOUR);
    finish_until_crash(&fixture, &intent, stage, "adopted");
    assert_eq!(
        fixture.store.physical_v3_kept(vehicle).expect("kept").as_ref(),
        Some(&intent.kept),
        "the capture is the kept base"
    );
    assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("head"), None);

    let generation = intent.kept.archive.as_ref().expect("archive").generation;
    let updates = import_publication_dir(&fixture.store)
        .join(import_publication_updates_name(vehicle, generation));
    let aside = root.path().join("updates-aside.json");
    std::fs::rename(&updates, &aside).expect("facts out of reach");
    let outcomes =
        publish_physical_after_handback(&fixture.store, &fixture.cursor_key, &fixture.gate)
            .expect("handback");
    assert!(
        matches!(outcomes.as_slice(), [(id, HandbackPhysicalOutcome::Withheld(_))] if *id == vehicle),
        "{outcomes:?}"
    );
    assert!(
        kept_capture_paths(&fixture, &intent).iter().all(|path| path.is_file()),
        "the hand-back kept the pending capture"
    );
    assert_eq!(
        fixture.store.physical_v3_kept(vehicle).expect("kept").as_ref(),
        Some(&intent.kept)
    );

    std::fs::rename(&aside, &updates).expect("facts back");
    let outcomes = resume(&fixture);
    assert!(
        matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
        "{outcomes:?}"
    );
    assert_routes_agree(&fixture, "after the restart");
}

/// Review finding 6: the archive is moved but moving the source sessions
/// fails. The run reports the failure, not a publication: the intent and
/// both capture files stay, the older head stays refused, and the restart
/// adopts the capture again and finishes the publication.
#[test]
fn design_later_60_failed_adoption_keeps_the_capture_and_reports_no_publication() {
    use std::os::unix::fs::DirBuilderExt;
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let (intent, stage, seam) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    let [archive, source] = kept_capture_paths(&fixture, &intent);
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&source)
        .expect("a directory in the way of the source sessions");

    let error = finish_import_physical(
        &fixture.store,
        &fixture.cursor_key,
        &fixture.gate,
        &intent,
        Some(stage),
        Some(&seam),
    )
    .expect_err("a failed adoption is not a publication");
    assert!(
        matches!(&error, SourceDbImportError::PublicationAdoption { vehicle_id, .. } if *vehicle_id == vehicle),
        "{error}"
    );
    assert!(archive.is_file(), "the moved archive stays");
    let generation = intent.kept.archive.as_ref().expect("archive").generation;
    assert!(
        import_publication_dir(&fixture.store)
            .join(kept_generation_source_name(vehicle, generation))
            .is_file(),
        "the unmoved source sessions stay"
    );
    assert!(
        fixture
            .store
            .import_publication_intent(vehicle)
            .expect("intent")
            .is_some_and(|recorded| recorded.committed && recorded.run_id == intent.run_id),
        "the committed intent stays"
    );
    let env = paired(&fixture);
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE),
        "the older head stays refused"
    );

    std::fs::remove_dir(&source).expect("the obstacle goes");
    let outcomes = resume(&fixture);
    assert!(
        matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
        "{outcomes:?}"
    );
    assert_routes_agree(&fixture, "after the restart");
}

/// Review finding 7 (the P3): a run killed while compacting its capture leaves a
/// raw candidate in the capture staging folder that no intent names. The
/// next sweep under the gate removes the candidate and its SQLite side
/// files, and leaves any other name.
#[test]
fn design_later_60_interrupted_capture_candidate_is_swept() {
    let fixture = fixture();
    let staging = import_publication_dir(&fixture.store).join(".staging");
    std::fs::create_dir_all(&staging).expect("capture staging");
    let candidate = format!("{}.sqlite", Uuid::new_v4());
    for name in [candidate.clone(), format!("{candidate}-journal")] {
        std::fs::write(staging.join(name), b"raw stage").expect("candidate");
    }
    std::fs::write(staging.join("notes.txt"), b"other").expect("other name");

    assert!(resume(&fixture).is_empty());
    let mut left: Vec<String> = std::fs::read_dir(&staging)
        .expect("staging")
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .collect();
    left.sort();
    assert_eq!(left, vec!["notes.txt".to_owned()]);
}

/// A killed import leaves its source capture and its scratch folder behind.
/// The next import removes both, and nothing that is not its own.
#[test]
fn an_import_removes_the_captures_a_killed_one_left() {
    let fixture = fixture();
    let staging = fixture.store.imports_dir().join(".staging");
    sweep_abandoned_captures(&fixture.store, &fixture.gate);
    assert!(!staging.exists(), "nothing to sweep creates nothing");
    std::fs::create_dir_all(&staging).expect("imports staging");
    let capture = format!("{}.sqlite", Uuid::new_v4());
    for name in [capture.clone(), format!("{capture}-journal"), "notes.txt".to_owned()] {
        std::fs::write(staging.join(name), b"synthetic").expect("file");
    }
    let scratch = staging.join(format!("{HISTORY_POSITION_REUSE_PREFIX}a1b2c3"));
    std::fs::create_dir_all(scratch.join("nested")).expect("scratch folder");
    std::fs::write(scratch.join("nested/copy.sqlite"), b"synthetic").expect("scratch copy");
    std::fs::create_dir(staging.join("another-folder")).expect("other folder");

    sweep_abandoned_captures(&fixture.store, &fixture.gate);
    let mut left: Vec<String> = std::fs::read_dir(&staging)
        .expect("staging")
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .collect();
    left.sort();
    assert_eq!(left, vec!["another-folder".to_owned(), "notes.txt".to_owned()]);
}

/// An import that fails after its capture moved to the kept directory leaves
/// a pair of files no record names. The next capture removes them, so failed
/// attempts do not add up.
#[test]
fn failed_attempts_leave_at_most_one_unnamed_kept_pair() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let history = base_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    for (attempt, name) in ["first", "second", "third"].into_iter().enumerate() {
        let run_id = begin_run(&fixture, T + attempt as i64);
        let mut stage = history_stage(root.path(), name, &history);
        let intent = capture_import_publication(
            &fixture.store,
            &fixture.gate,
            run_id,
            &fixture.binding,
            stage.stage_mut(),
            &projected.snapshot.drives,
            &projected.snapshot.charges,
            &updates_source(),
            None,
        )
        .expect("capture");
        install_import_publication_capture_files(&fixture.store, &fixture.gate, &intent)
            .expect("move");
        fixture.store.abort_import_generation(run_id).expect("the finalisation fails");
        let kept = std::fs::read_dir(physical_kept_dir(&fixture.store))
            .expect("kept directory")
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .count();
        assert_eq!(kept, 2, "{name}: one archive and its source sessions");
    }
}

/// Review finding 4: the restart's publication of a committed import is
/// refused for a reason that passes, then a retried import captures but
/// never commits, by an abort or by a restart. The earlier committed intent
/// stays live meanwhile and comes back with its capture, so the next restart
/// finishes it.
#[test]
fn design_later_60_uncommitted_retry_keeps_the_earlier_committed_intent() {
    for ending in ["abort", "restart"] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        let vehicle = fixture.binding.vehicle_id;
        publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
            .expect("base head")
            .expect("served base");
        let history = successor_history();
        let (earlier, stage, _) =
            commit_captured_import(&fixture, root.path(), "earlier", &history, T + 3 * HOUR);
        drop(stage);
        let generation = earlier.kept.archive.as_ref().expect("archive").generation;
        let updates = import_publication_dir(&fixture.store)
            .join(import_publication_updates_name(vehicle, generation));
        let aside = root.path().join("updates-aside.json");
        std::fs::rename(&updates, &aside).expect("facts out of reach");
        assert!(
            matches!(resume(&fixture).as_slice(), [(_, ImportPublicationOutcome::Refused(_))]),
            "{ending}"
        );

        let projected = project_vehicle(&history, CAR).expect("projection");
        let run_id = begin_run(&fixture, T + 4 * HOUR);
        let mut stage = history_stage(root.path(), "retry", &history);
        capture_import_publication(
            &fixture.store,
            &fixture.gate,
            run_id,
            &fixture.binding,
            stage.stage_mut(),
            &projected.snapshot.drives,
            &projected.snapshot.charges,
            &updates_source(),
            None,
        )
        .expect("the retry captures");
        drop(stage);
        match ending {
            "abort" => fixture.store.abort_import_generation(run_id).expect("abort"),
            _ => {
                fixture
                    .store
                    .open()
                    .expect("catalogue")
                    .execute("DELETE FROM import_generations", [])
                    .expect("the restart drops abandoned generations");
            }
        }
        if ending == "abort" {
            assert!(
                fixture
                    .store
                    .import_publication_intent(vehicle)
                    .expect("intent")
                    .is_some_and(|recorded| recorded.committed && recorded.run_id == earlier.run_id),
                "the abort put the earlier committed intent back"
            );
        }

        std::fs::rename(&aside, &updates).expect("facts back");
        let outcomes = resume(&fixture);
        assert!(
            matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
            "{ending}: {outcomes:?}"
        );
        assert_routes_agree(&fixture, ending);
        assert_eq!(fixture.store.import_publication_intent(vehicle).expect("intent"), None);
        assert!(capture_files(&fixture).is_empty(), "{ending}: {:?}", capture_files(&fixture));
    }
}

/// A compatibility import supersedes a committed but unfinished direct
/// publication. Backups must be possible without restarting the Hub.
#[test]
fn a_changed_compatibility_commit_releases_only_the_superseded_backup_hold() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    publish_physical(
        &fixture,
        history_stage(root.path(), "base", &base_history()),
        None,
    )
    .expect("base head")
    .expect("served base");

    let mut history = successor_history();
    let (pending, stage, _) =
        commit_captured_import(&fixture, root.path(), "pending", &history, T + 3 * HOUR);
    drop(stage);
    let (fixture, blocked) =
        with_gate_released(fixture, |store| store.begin_backup_snapshot().err());
    assert!(matches!(
        blocked,
        Some(crate::db::StoreError::BackupImportPublicationPending(id)) if id == vehicle
    ));

    history
        .drives
        .push(source_drive(14, T + 3 * HOUR, T + 3 * HOUR + 10 * MINUTE));
    let projected = project_vehicle(&history, CAR).expect("projection");
    let mut planned = plan(&fixture, &projected);
    let run_id = begin_run(&fixture, T + 4 * HOUR);
    fixture
        .store
        .record_uncaptured_import_publication(&fixture.gate, run_id, vehicle)
        .expect("compatibility marker");
    let capture = capture_everything(&fixture, run_id, &projected);
    assert_eq!(
        fixture
            .store
            .import_publication_intent(vehicle)
            .unwrap()
            .unwrap()
            .run_id,
        pending.run_id,
        "staging alone must not release the previous hold"
    );
    publish_captured(&fixture, &projected, run_id, capture, &mut planned)
        .expect("changed lineage commit");
    let revision = fixture
        .store
        .physical_v3_import_revision(vehicle)
        .unwrap()
        .unwrap();
    assert_eq!((revision.run_id, revision.head), (run_id, None));
    assert_eq!(client(&fixture).drives.len(), 5);
    let (fixture, backup) =
        with_gate_released(fixture, |store| store.begin_backup_snapshot().map(drop));
    backup.expect("the superseded capture is no longer required by this backup");
    assert!(
        fixture
            .store
            .import_publication_intent(vehicle)
            .unwrap()
            .is_none()
    );
    assert!(resume(&fixture).is_empty());
}

/// Review finding 3: a compatibility import records no capture and commits
/// changed history into a vehicle without the seam. Its commit makes it the
/// vehicle's import revision with no head, so the older 1.4 head is refused
/// instead of served beside the newer lineage, until the next import that
/// records a capture publishes a coherent head.
#[test]
fn design_later_60_uncaptured_compatibility_commit_refuses_the_older_head() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    assert_routes_agree(&fixture, "before the compatibility import");

    let history = successor_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let mut planned = plan(&fixture, &projected);
    let run_id = begin_run(&fixture, T + 3 * HOUR);
    fixture
        .store
        .record_uncaptured_import_publication(&fixture.gate, run_id, vehicle)
        .expect("no capture is marked before the commit");
    let capture = capture_everything(&fixture, run_id, &projected);
    publish_captured(&fixture, &projected, run_id, capture, &mut planned).expect("lineage commit");
    assert!(!fixture.store.import_seam_present(vehicle).expect("seam"));
    assert_eq!(client(&fixture).drives.len(), 4, "the lineage committed the new drives");
    let env = paired(&fixture);
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE),
        "the older 1.4 head is refused once the compatibility import committed"
    );
    let revision = fixture
        .store
        .physical_v3_import_revision(vehicle)
        .expect("revision")
        .expect("recorded by the commit");
    assert_eq!((revision.run_id, revision.kept, revision.head), (run_id, None, None));
    assert!(resume(&fixture).is_empty(), "there is no capture to finish from");

    let (intent, stage, seam) =
        commit_captured_import(&fixture, root.path(), "full", &history, T + 4 * HOUR);
    finish_import_physical(
        &fixture.store,
        &fixture.cursor_key,
        &fixture.gate,
        &intent,
        Some(stage),
        Some(&seam),
    )
    .expect("publication")
    .expect("physical head");
    assert_routes_agree(&fixture, "after the next full import");
}

/// PG-1: a handback that finishes an interrupted import's publication logs
/// that resume once (the finished publication's own phases log beside it).
#[test]
fn pg1_handback_logs_the_resume_of_an_interrupted_import_once() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    let (_intent, stage, _) =
        commit_captured_import(&fixture, root.path(), "successor", &successor_history(), T + 3 * HOUR);
    drop(stage);
    let (outcomes, text) = crate::physical_publication::capture_handback_log(|| {
        publish_physical_after_handback(&fixture.store, &fixture.cursor_key, &fixture.gate)
            .expect("handback publication")
    });
    drop(outcomes);
    assert_eq!(text.matches("phase=resume").count(), 1, "{text}");
}

#[test]
fn a_failed_parent_sync_keeps_both_files_available_for_adoption_after_restart() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    publish_physical(
        &fixture,
        history_stage(root.path(), "base", &base_history()),
        None,
    )
    .expect("base head")
    .expect("served base");
    let (intent, stage, _) = commit_captured_import(
        &fixture,
        root.path(),
        "successor",
        &successor_history(),
        T + 3 * HOUR,
    );
    let directory = physical_kept_dir(&fixture.store);
    let paths = kept_capture_paths(&fixture, &intent);
    let before = capture_files(&fixture);
    assert_eq!(before.len(), 3);
    drop(stage);
    for _ in 0..2 {
        crate::source_db_stage::FAIL_PARENT_SYNC_FOR
            .with(|target| *target.borrow_mut() = Some(directory.clone()));
        let outcomes = resume(&fixture);
        assert!(
            matches!(
                outcomes.as_slice(),
                [(_, ImportPublicationOutcome::Refused(reason))]
                    if reason.contains("sync private stage directory")
            ),
            "{outcomes:?}"
        );
        assert!(directory.is_dir());
        assert!(paths.iter().all(|p| !p.exists()));
        assert_eq!(capture_files(&fixture), before);
        assert!(
            fixture
                .store
                .physical_v3_kept(vehicle)
                .expect("kept")
                .is_none()
        );
    }
    let outcomes = resume(&fixture);
    assert!(
        matches!(
            outcomes.as_slice(),
            [(_, ImportPublicationOutcome::Finished(Some(_)))]
        ),
        "{outcomes:?}"
    );
    assert_eq!(
        fixture
            .store
            .physical_v3_kept(vehicle)
            .expect("kept")
            .as_ref(),
        Some(&intent.kept)
    );
    assert!(paths.iter().all(|p| p.is_file()));
    assert_routes_agree(&fixture, "retry after a parent sync failure");
}

#[test]
fn widened_charge_restarts_after_lineage_and_survives_disjoint_handback() {
    use super::charges::{
        charge_history, hub_charges, source_process, source_sample, store_charges,
    };
    for split in [true, false] {
        let fixture = fixture();
        let root = crate::private_tempdir().unwrap();
        let vehicle = fixture.binding.vehicle_id;
        let local = HUB_ID_BASE + 21;
        let sample = HUB_ID_BASE + 2101;
        let start = T - 10 * MINUTE;
        let end = T + 25 * MINUTE;
        hub_charges(
            &fixture,
            (1, T, T + HOUR),
            &[(local, T + 5 * MINUTE, T + 30 * MINUTE)],
            &[(sample, local, end)],
            &[],
        );
        let mut history = charge_history(
            vec![source_process(21, start, T + 20 * MINUTE)],
            vec![source_sample(2101, 21, T - 5 * MINUTE)],
        );
        // A complete source charge has a position. The physical route
        // needs it even after a kept sample extends the stored interval.
        history.positions.push(source_position(1, None, start));
        history.charging_processes[0].position_id = Some(1);
        let (_, stage, packs) = commit_captured_import(
            &fixture,
            root.path(),
            "widened-charge",
            &history,
            T + 3 * HOUR,
        );
        drop(stage);
        assert_eq!(
            packs.charge(21),
            Some(crate::import::source_db::seam::PackedSession::Keep {
                bounds: Some((start, Some(end)))
            })
        );
        let check = |fixture: &Fixture| {
            let stored = store_charges(&fixture.store, vehicle);
            assert_eq!(stored.get(&21), Some(&(start, Some(end))));
            assert!(!stored.contains_key(&local));
        };
        check(&fixture);
        let projected = project_vehicle(&history, CAR).unwrap();
        let (dry, _) = fixture
            .store
            .dry_run_handback_with_rows(
                vehicle,
                CAR,
                &projected.snapshot.drives,
                &projected.snapshot.charges,
            )
            .unwrap();
        assert!(dry.ahead.restated_charges.is_empty());
        let (fixture, outcomes) = resume_after_interruption(fixture, split);
        assert!(
            matches!(outcomes.as_slice(),[(id,ImportPublicationOutcome::Finished(Some(_)))] if *id==vehicle),
            "split={split}: {outcomes:?}"
        );
        let env = paired(&fixture);
        let read = || {
            let mirror = PhysicalClient::bootstrap(&env, &fixture)
                .expect("served charge")
                .mirror;
            assert_eq!(mirror.charges.get(&21), Some(&(start, Some(end))));
            assert_eq!(mirror.samples.get(&sample), Some(&(21, end)));
            assert_eq!(mirror.samples.get(&2101), Some(&(21, T - 5 * MINUTE)));
            assert!(!mirror.charges.contains_key(&local));
        };
        read();
        hub_charges(
            &fixture,
            (2, T + 4 * HOUR, T + 5 * HOUR),
            &[],
            &[],
            &[(HUB_ID_BASE + 77, T + 4 * HOUR + MINUTE)],
        );
        let result =
            publish_physical_after_handback(&fixture.store, &fixture.cursor_key, &fixture.gate)
                .unwrap();
        assert!(
            matches!(result.as_slice(),[(id,HandbackPhysicalOutcome::Published(_))] if *id==vehicle),
            "{result:?}"
        );
        check(&fixture);
        read();
    }
}

#[test]
fn widened_charge_changed_after_lineage_requires_restatement() {
    use super::charges::{charge_history, hub_charges, source_process, source_sample};
    let fixture = fixture();
    let root = crate::private_tempdir().unwrap();
    let mut history = charge_history(
        vec![source_process(21, T - 10 * MINUTE, T + 20 * MINUTE)],
        vec![source_sample(2101, 21, T - 5 * MINUTE)],
    );
    history
        .positions
        .push(source_position(1, None, T - 10 * MINUTE));
    history.charging_processes[0].position_id = Some(1);
    let (_, stage, _) =
        commit_captured_import(&fixture, root.path(), "changed-charge", &history, T - HOUR);
    drop(stage);
    let local = HUB_ID_BASE + 21;
    hub_charges(
        &fixture,
        (1, T, T + HOUR),
        &[(local, T + 5 * MINUTE, T + 30 * MINUTE)],
        &[(HUB_ID_BASE + 2101, local, T + 25 * MINUTE)],
        &[],
    );
    let (_, outcomes) = resume_after_interruption(fixture, true);
    assert!(
        matches!(outcomes.as_slice(),[(_,ImportPublicationOutcome::Refused(reason))] if reason.contains("restates an imported row")),
        "{outcomes:?}"
    );
}

/// A capture that finds no room keeps the typed refusal, which a rebuild
/// names as insufficient free space.
#[test]
fn a_capture_short_of_room_keeps_its_reason() {
    use crate::source_db_stage::{STAGE_AVAILABLE, SourceDbStageError};
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let history = base_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let run_id = begin_run(&fixture, T);
    let mut stage = history_stage(root.path(), "short", &history);
    STAGE_AVAILABLE.set(Some(1));
    let result = capture_import_publication(
        &fixture.store,
        &fixture.gate,
        run_id,
        &fixture.binding,
        stage.stage_mut(),
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        &updates_source(),
        None,
    );
    STAGE_AVAILABLE.set(None);
    let error = result.expect_err("no room for the capture");
    assert!(
        matches!(error, SourceDbImportError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })),
        "{error:?}"
    );
    assert!(capture_files(&fixture).is_empty());
}

/// The same when the new head of a rebuild or a repeat does not fit.
#[test]
fn a_successor_head_short_of_room_keeps_its_reason() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let history = base_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let (intent, stage, _packs) = commit_captured_import(&fixture, root.path(), "base", &history, T);
    let updates = updates_source();
    let mut input = HistoryCatchupInput {
        intent: &intent,
        legacy_head: (Uuid::new_v4(), 1, Sha256Digest::of_bytes(b"head")),
        updates: &updates,
        drives: &projected.snapshot.drives,
        charges: &projected.snapshot.charges,
        stage: Some(stage),
        policy: CaptureCutoverPolicy::HistorySnapshot,
    };
    crate::hub_pack::TEST_PACK_SPACE.set(Some(|_| 0));
    let result = prepare_history_catchup(
        &fixture.store, &fixture.cursor_key, &fixture.gate, &mut input, None, false,
    );
    crate::hub_pack::TEST_PACK_SPACE.set(None);
    let error = result.err().expect("no room for the head");
    assert!(
        matches!(
            error,
            SourceDbImportError::PhysicalPublication(
                crate::physical_publication::SourceDbPhysicalPublicationError::Pack(
                    crate::hub_pack::ProjectionPackError::InsufficientFreeSpace { .. }
                )
            )
        ),
        "{error:?}"
    );
}

/// A restart and a hand-back that find no room to open the capture mark the
/// refusal as one of space. The capture stays pending and finishes later.
#[test]
fn a_resumed_publication_short_of_room_stays_pending() {
    use crate::source_db_stage::KEPT_DECODE_AVAILABLE;
    for split in [false, true] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        let (_, stage, _) =
            commit_captured_import(&fixture, root.path(), "short", &successor_history(), T);
        drop(stage);
        KEPT_DECODE_AVAILABLE.set(Some(0));
        let (fixture, outcomes) = resume_after_interruption(fixture, split);
        KEPT_DECODE_AVAILABLE.set(None);
        assert!(
            matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Refused(refusal))]
                if refusal.short_of_room),
            "split={split}: {outcomes:?}"
        );
        assert_eq!(fixture.store.import_publication_intents().expect("intents").len(), 1);
        let (_, outcomes) = resume_after_interruption(fixture, split);
        assert!(
            matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]),
            "split={split}: {outcomes:?}"
        );
    }
}

/// Allocated bytes of one file.
fn allocated(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).expect("file").blocks() * 512
}

/// What a killed import left counts as room for the next one, and the settle
/// step removes it before that import stages anything.
#[test]
fn a_killed_imports_files_count_as_room_and_go_first() {
    use std::os::unix::fs::DirBuilderExt;
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let history = base_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let run_id = begin_run(&fixture, T);
    let mut stage = history_stage(root.path(), "killed", &history);
    // Killed between its capture and its commit.
    capture_import_publication(
        &fixture.store,
        &fixture.gate,
        run_id,
        &fixture.binding,
        stage.stage_mut(),
        &projected.snapshot.drives,
        &projected.snapshot.charges,
        &updates_source(),
        None,
    )
    .expect("capture");
    // Killed before its intent.
    let orphan = import_publication_dir(&fixture.store)
        .join(format!("{}.{}.stage", Uuid::new_v4(), Uuid::new_v4()));
    std::fs::write(&orphan, vec![7_u8; 1 << 16]).expect("orphan");
    let staging = fixture.store.imports_dir().join(".staging");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&staging).expect("staging");
    let staged = staging.join(format!("direct-capture-v1-{}.sqlite", Uuid::new_v4()));
    write_private_file(&staged, &[7_u8; 1 << 16]).expect("staged capture");

    let files: u64 = capture_files(&fixture)
        .iter()
        .map(|name| allocated(&import_publication_dir(&fixture.store).join(name)))
        .sum::<u64>()
        + allocated(&staged);
    let data_dir = fixture.store.imports_dir().parent().expect("data folder").to_owned();
    assert_eq!(interrupted_import_bytes(&data_dir), files);
    assert!(orphan.exists() && staged.exists(), "counting removes nothing");

    settle_interrupted_imports(&fixture.store, &fixture.cursor_key, &fixture.gate).expect("settled");
    assert!(capture_files(&fixture).is_empty(), "{:?}", capture_files(&fixture));
    assert!(!staged.exists());
    assert_eq!(interrupted_import_bytes(&data_dir), 0);
}

/// A committed import's capture finishes its publication: it is not room.
#[test]
fn a_committed_imports_capture_is_not_room() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let history = base_history();
    let (_intent, _stage, _packs) =
        commit_captured_import(&fixture, root.path(), "base", &history, T);
    assert!(!capture_files(&fixture).is_empty());
    let data_dir = fixture.store.imports_dir().parent().expect("data folder").to_owned();
    assert_eq!(interrupted_import_bytes(&data_dir), 0);
}

#[test]
fn failed_capture_adoption_logs_no_private_file_name() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let (intent, _stage, _seam) = commit_captured_import(
        &fixture, root.path(), "synthetic-capture", &base_history(), T + HOUR,
    );
    let archive = intent.kept.archive.as_ref().expect("captured archive");
    let name = kept_archive_name(intent.binding.vehicle_id, archive.generation);
    std::fs::remove_file(import_publication_dir(&fixture.store).join(&name))
        .expect("remove synthetic capture");

    let mut reason = String::new();
    let output = crate::test_log_capture::during(|| {
        let error = finish_import_physical(
            &fixture.store, &fixture.cursor_key, &fixture.gate, &intent, None, None,
        ).expect_err("missing capture must refuse adoption");
        assert!(error.to_string().contains(&name), "returned error retains the file name");
        match error {
            SourceDbImportError::PublicationAdoption { reason: returned, .. } => reason = returned,
            other => panic!("unexpected error: {other}"),
        }
    });
    assert!(!reason.is_empty());
    assert!(output.lines().any(|line| line.contains(" WARN ")
        && line.contains("the import's capture was not kept")), "{output}");
    for line in output.lines().filter(|line| {
        !line.starts_with("test TRACE ") || line.contains(" tesatlas_hub::")
            || line.contains(" recorder.") || line.contains(" collector.")
    }) {
        assert!(!line.contains(&name), "{line}");
        assert!(!line.contains(&reason), "{line}");
        assert!(!line.contains(&intent.binding.vehicle_id.to_string()), "{line}");
        assert!(!line.contains("synthetic-capture"), "{line}");
    }
}
