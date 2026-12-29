// SPDX-License-Identifier: AGPL-3.0-only

//! The compact kept archive (DEC-250): each import keeps one compressed,
//! versioned archive of its sealed physical stage instead of the raw stage;
//! a changed handback decodes it into one owned working stage and publishes
//! exactly what the legacy raw stage's handback publishes. Legacy bases stay
//! readable and are converted after their handback; every crash point leaves
//! the old or the new pair named, never half.

use super::*;

/// The vehicle's kept files: names in the kept directory and in its
/// `.staging`, sorted.
fn kept_files(fixture: &Fixture) -> (Vec<String>, Vec<String>) {
    let list = |path: std::path::PathBuf| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(path)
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
    };
    let directory = physical_kept_dir(&fixture.store);
    (list(directory.clone()), list(directory.join(".staging")))
}

fn kept_record(fixture: &Fixture) -> crate::db::PhysicalV3Kept {
    fixture
        .store
        .physical_v3_kept(fixture.binding.vehicle_id)
        .expect("record")
        .expect("a kept base")
}

/// The record's kept pair, and nothing else, is in the kept directory.
fn assert_only_the_recorded_pair(fixture: &Fixture) {
    let vehicle = fixture.binding.vehicle_id;
    let kept = kept_record(fixture);
    let (files, staging) = kept_files(fixture);
    match &kept.archive {
        Some(archive) => {
            let mut expected = vec![
                kept_archive_name(vehicle, archive.generation),
                kept_generation_source_name(vehicle, archive.generation),
            ];
            expected.sort();
            assert_eq!(files, expected);
            assert!(staging.is_empty(), "no stage is kept: {staging:?}");
        }
        None => {
            assert_eq!(files, vec![format!("{vehicle}.source.json")]);
            assert_eq!(staging, vec![format!("{vehicle}.sqlite")]);
        }
    }
}

/// Turns the vehicle's kept archive into the legacy raw stage and source
/// file an earlier build kept, with the same logical digest, as a store
/// upgraded from that build holds.
pub(super) fn make_legacy(fixture: &Fixture) {
    let store = &fixture.store;
    let vehicle = fixture.binding.vehicle_id;
    let kept = kept_record(fixture);
    let archive = kept.archive.clone().expect("an archive");
    let (working, _) =
        open_kept_working(store, vehicle, &kept, &fixture.binding).expect("decoded");
    let stage = working.take();
    let path = stage.path().to_path_buf();
    drop(stage);
    std::fs::rename(&path, kept_stage_path(store, vehicle)).expect("the legacy stage");
    std::fs::copy(
        physical_kept_dir(store).join(kept_generation_source_name(vehicle, archive.generation)),
        legacy_kept_source_path(store, vehicle),
    )
    .expect("the legacy source");
    let legacy = crate::db::PhysicalV3Kept {
        archive: None,
        ..kept.clone()
    };
    assert!(
        store
            .swap_physical_v3_kept(&fixture.gate, vehicle, Some(&kept), Some(&legacy), false)
            .expect("legacy record")
    );
    remove_superseded_kept_files(store, vehicle, Some(&legacy));
    assert_only_the_recorded_pair(fixture);
}

/// Copies a directory tree with its permissions.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        let kind = entry.file_type().expect("type");
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target).expect("copy");
        }
    }
    std::fs::set_permissions(to, std::fs::metadata(from).expect("mode").permissions())
        .expect("mode");
}

/// An identical second store: the same catalogue, packs and kept files.
fn clone_fixture(fixture: &Fixture) -> Fixture {
    let temporary = crate::private_tempdir().expect("copy");
    let root = temporary.path().join("store");
    copy_tree(fixture._temporary.path(), &root);
    let store = HubStore::open_existing(&root).expect("copied store");
    let gate = store.try_acquire_publication_gate().expect("gate");
    Fixture {
        _temporary: temporary,
        store,
        binding: fixture.binding.clone(),
        car: fixture.car.clone(),
        gate,
        cursor_key: CursorKey::from_bytes([41; 32]),
    }
}

/// What a handback published, without receipt ids or times: the head, its
/// packs and each changed set's packs and counts.
fn published_state(fixture: &Fixture) -> (Uuid, Vec<String>, Vec<(i64, String, i64, i64, i64)>) {
    let head = current_snapshot(fixture);
    let connection = fixture.store.open().expect("catalogue");
    let mut statement = connection
        .prepare(
            "SELECT pack.ordinal, pack.sha256, transition.total_rows,
                    transition.total_uncompressed_bytes, transition.impacted_roots_count
               FROM physical_v3_delta_packs AS pack
               JOIN physical_v3_delta_transitions AS transition
                 ON transition.target_receipt_id = pack.target_receipt_id
              WHERE transition.vehicle_id = ?1
              ORDER BY transition.target_manifest_signed_sha256, pack.ordinal",
        )
        .expect("deltas");
    let deltas = statement
        .query_map([fixture.binding.vehicle_id.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .expect("deltas")
        .collect::<Result<_, _>>()
        .expect("deltas");
    (head, head_packs(&fixture.store, head), deltas)
}

/// The handback planned from the kept archive publishes what the legacy
/// raw stage's handback publishes on an identical store: the same outcome,
/// head, packs and changed sets. The legacy base is converted after it.
fn assert_archive_matches_legacy(fixture: &Fixture) -> HandbackPhysicalOutcome {
    let legacy = clone_fixture(fixture);
    make_legacy(&legacy);
    reset_check_counters();
    let archive_outcome = handback(fixture);
    let decodes = crate::hub_pack::verifications()
        .iter()
        .filter(|verification| verification.place == "kept-archive-decode" && verification.ok)
        .count();
    assert_eq!(decodes, 1, "the changed handback decodes the archive once");
    let legacy_outcome = handback(&legacy);
    assert_eq!(archive_outcome, legacy_outcome);
    assert_eq!(published_state(fixture), published_state(&legacy));
    assert!(kept_record(&legacy).archive.is_some(), "the legacy base is converted");
    assert_eq!(kept_record(&legacy).stage, kept_record(fixture).stage);
    assert_only_the_recorded_pair(&legacy);
    assert_only_the_recorded_pair(fixture);
    archive_outcome
}

/// An import keeps one compact archive and its generation's source file;
/// no raw stage stays.
#[test]
fn handback_kept_archive_replaces_the_raw_kept_stage() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_with_positions(), None);
    let kept = kept_record(&fixture);
    let archive = kept.archive.as_ref().expect("an archive");
    assert_eq!(archive.format, crate::source_db_stage::KEPT_ARCHIVE_FORMAT);
    assert!(archive.bytes < archive.decoded_bytes, "compressed");
    assert_only_the_recorded_pair(&fixture);
    // A second import replaces the pair and removes the first.
    publish_kept(&fixture, root.path(), "again", &base_with_positions(), None);
    let again = kept_record(&fixture);
    assert_ne!(again.archive.as_ref().unwrap().generation, archive.generation);
    assert_eq!(again.stage, kept.stage, "the same rows, the same logical digest");
    assert_only_the_recorded_pair(&fixture);
}

/// Decoding leaves a usable private stage, while the kept pair remains
/// available to reopen without retaining a compressed copy in scratch.
#[test]
fn handback_kept_archive_releases_the_compressed_copy_after_decode() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_with_positions(), None);
    let kept = kept_record(&fixture);
    let archive = kept.archive.as_ref().expect("an archive");
    let directory = physical_kept_dir(&fixture.store);
    let name = kept_archive_name(fixture.binding.vehicle_id, archive.generation);
    let paths = [
        directory.join(&name),
        directory.join(kept_generation_source_name(fixture.binding.vehicle_id, archive.generation)),
    ];
    let before = paths.each_ref().map(|path| std::fs::read(path).expect("kept file"));
    let scratch = crate::private_tempdir().expect("scratch");
    assert_eq!(std::fs::metadata(scratch.path()).expect("scratch mode").permissions().mode() & 0o077, 0);
    let working = open_archived_working_in_scratch(
        &directory, &kept, archive, &fixture.binding, scratch.path(),
    )
    .expect("decoded working stage");
    assert_eq!(working.stage().path().parent(), Some(scratch.path().join(".staging").as_path()));
    assert_eq!(working.stage().sealed_logical_digest().expect("usable stage").to_string(), kept.stage);
    assert_eq!(paths.each_ref().map(|path| std::fs::read(path).expect("kept file")), before);
    assert_only_the_recorded_pair(&fixture);

    let retry_scratch = crate::private_tempdir().expect("retry scratch");
    let reopened = open_archived_working_in_scratch(
        &directory, &kept, archive, &fixture.binding, retry_scratch.path(),
    )
    .expect("kept archive reopens");
    assert_eq!(reopened.stage().sealed_logical_digest().expect("reopened stage").to_string(), kept.stage);
    assert_eq!(paths.each_ref().map(|path| std::fs::read(path).expect("kept file")), before);
    assert!(!scratch.path().join(&name).exists(), "compressed archive copy remains in scratch");
}

/// Old against new with a window's drive: the archive's head and changed
/// set are the legacy path's.
#[test]
fn handback_kept_archive_matches_the_legacy_path_with_a_changed_drive() {
    let (fixture, _root, env) = planned_then_refused(true);
    assert_eq!(
        assert_archive_matches_legacy(&fixture),
        published(PhysicalV3PublicationKind::Rotation)
    );
    assert!(current_head_has_a_changed_set(&fixture));
    let fresh = PhysicalClient::bootstrap(&env, &fixture).expect("served");
    assert!(fresh.mirror.drives.contains_key(&(HUB_ID_BASE + 102)));
}

/// Old against new where coverage meets the kept stage's source children
/// across the seam: the covered source position goes on both paths.
#[test]
fn handback_kept_archive_matches_the_legacy_path_across_the_seam() {
    let (fixture, _root, env) = planned_then_refused(false);
    {
        let connection = fixture.store.open().expect("catalogue");
        connection
            .execute(
                "INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, sealed)
                 VALUES (3, 'grant-3', ?1, ?2, '[]', 'handback')",
                params![T - 8 * HOUR - MINUTE, T - 8 * HOUR + MINUTE],
            )
            .expect("coverage over a source position");
    }
    assert_eq!(
        assert_archive_matches_legacy(&fixture),
        published(PhysicalV3PublicationKind::Rotation)
    );
    let fresh = PhysicalClient::bootstrap(&env, &fixture).expect("served");
    assert!(!fresh.mirror.positions.contains_key(&1003));
    assert!(fresh.mirror.positions.contains_key(&1001));
}

/// Old against new without recorded inputs: both plan in full and publish
/// the same unchanged head; the month retry then prepares it from the
/// archive alone.
#[test]
fn handback_kept_archive_matches_the_legacy_path_unchanged_and_month_retry() {
    let (fixture, _root, env) = planned_then_refused(false);
    let vehicle = fixture.binding.vehicle_id;
    let head = current_snapshot(&fixture);
    fixture
        .store
        .record_physical_v3_handback_plan(&fixture.gate, vehicle, None)
        .expect("forget the inputs");
    crate::physical_publication::FAIL_NEXT_PREPARATION.with(|fail| fail.set(true));
    assert_eq!(
        assert_archive_matches_legacy(&fixture),
        published(PhysicalV3PublicationKind::Unchanged)
    );
    assert_eq!(current_snapshot(&fixture), head);
    fixture
        .store
        .open()
        .expect("catalogue")
        .execute("DELETE FROM prepared_map_months WHERE vehicle_id = ?1", [vehicle.to_string()])
        .expect("the prepared map is missing");
    close_window(&fixture, 3, T + 4 * HOUR, false);
    reset_check_counters();
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Unchanged));
    let log = crate::hub_pack::verifications();
    assert_eq!(
        log.iter().filter(|verification| verification.place == "kept-archive-decode").count(),
        1,
        "the month retry decodes the archive once: {log:#?}"
    );
    assert!(
        fixture.store.physical_v3_handback_plan(vehicle).expect("record").expect("inputs").prepared
    );
    PhysicalClient::bootstrap(&env, &fixture).expect("served");
}

/// The served head and a restating plan never decode the archive.
#[test]
fn handback_kept_archive_is_not_decoded_for_a_served_head() {
    let (fixture, _root, _env) = planned_then_refused(false);
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Unchanged));
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current);
    assert!(
        !crate::hub_pack::verifications()
            .iter()
            .any(|verification| verification.place == "kept-archive-decode"),
        "no decode"
    );
}

/// A kept archive whose bytes changed, or that is missing, is refused: the
/// head stays refused, nothing is decoded into place.
#[test]
fn handback_kept_archive_refuses_a_corrupt_or_missing_archive() {
    for damage in ["flip", "truncate", "missing"] {
        let (fixture, _root, env) = planned_then_refused(true);
        let vehicle = fixture.binding.vehicle_id;
        let archive = kept_record(&fixture).archive.expect("an archive");
        let path = physical_kept_dir(&fixture.store).join(kept_archive_name(vehicle, archive.generation));
        let mut bytes = std::fs::read(&path).expect("archive");
        match damage {
            "flip" => {
                let middle = bytes.len() / 2;
                bytes[middle] ^= 0x55;
                std::fs::write(&path, &bytes).expect("damage");
            }
            "truncate" => std::fs::write(&path, &bytes[..bytes.len() - 7]).expect("damage"),
            _ => std::fs::remove_file(&path).expect("remove"),
        }
        let head = current_snapshot(&fixture);
        match handback(&fixture) {
            HandbackPhysicalOutcome::Withheld(reason) => {
                assert!(reason.contains("the kept archive"), "{damage}: {reason}");
            }
            other => panic!("{damage}: a damaged archive was planned: {other:?}"),
        }
        assert_eq!(current_snapshot(&fixture), head);
        assert!(kept_files(&fixture).1.is_empty(), "{damage}: no working stage is left");
        assert_eq!(
            PhysicalClient::bootstrap(&env, &fixture).err(),
            Some(axum::http::StatusCode::NOT_ACCEPTABLE)
        );
    }
}

/// Removes the interrupted compaction candidates a crash left in the kept
/// `.staging` (the census's orphan shape: a UUID no vehicle has), as its
/// reclaim does, and returns how many there were.
fn reclaim_orphan_candidates(fixture: &Fixture) -> usize {
    let (_, staging) = kept_files(fixture);
    let vehicle = format!("{}.sqlite", fixture.binding.vehicle_id);
    let mut removed = 0;
    for name in staging {
        if name == vehicle {
            continue;
        }
        let orphan = name
                .strip_suffix(".sqlite")
                .is_some_and(|stem| Uuid::parse_str(stem).is_ok());
        assert!(orphan, "an unexpected staging file: {name}");
        std::fs::remove_file(physical_kept_dir(&fixture.store).join(".staging").join(name))
            .expect("reclaim");
        removed += 1;
    }
    removed
}

fn crash_at(point: &'static str, run: impl FnOnce()) {
    crate::source_db_stage::KEPT_ARCHIVE_CRASH_AT.with(|at| at.set(Some(point)));
    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    crate::source_db_stage::KEPT_ARCHIVE_CRASH_AT.with(|at| at.set(None));
    assert!(crashed.is_err(), "the run crashed at {point}");
}

/// A legacy base is planned and then converted; a crash at any point of the
/// conversion leaves the legacy pair or the new archive pair named, never
/// half, and the next handback plans from it and tidies the other.
#[test]
fn handback_kept_archive_legacy_conversion_crash_points() {
    for point in ["candidate", "partial", "files", "swap"] {
        let (fixture, _root, env) = planned_then_refused(true);
        make_legacy(&fixture);
        let kept = kept_record(&fixture);
        let source = std::fs::read(legacy_kept_source_path(&fixture.store, fixture.binding.vehicle_id))
            .expect("legacy source");
        let legacy = SourceDbStage::open_sealed_to_copy(kept_stage_path(
            &fixture.store,
            fixture.binding.vehicle_id,
        ))
        .expect("legacy stage");
        crash_at(point, || {
            convert_legacy_kept(&fixture.store, &fixture.gate, &kept, &fixture.binding, &legacy, &source);
        });
        drop(legacy);
        assert_eq!(
            reclaim_orphan_candidates(&fixture),
            usize::from(matches!(point, "candidate" | "partial")),
            "{point}"
        );
        let after = kept_record(&fixture);
        assert_eq!(after.stage, kept.stage, "{point}");
        assert_eq!(after.archive.is_some(), point == "swap", "{point}: old or new, never half");
        // The restart's handback plans from the named pair and tidies.
        assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation), "{point}");
        assert!(kept_record(&fixture).archive.is_some(), "{point}: converted by now");
        assert_only_the_recorded_pair(&fixture);
        PhysicalClient::bootstrap(&env, &fixture).expect("served");
    }

    let (fixture, _root, env) = planned_then_refused(true);
    make_legacy(&fixture);
    let vehicle = fixture.binding.vehicle_id;
    let kept = kept_record(&fixture);
    let paths = [
        kept_stage_path(&fixture.store, vehicle),
        legacy_kept_source_path(&fixture.store, vehicle),
    ];
    let before = paths
        .each_ref()
        .map(|path| std::fs::read(path).expect("original legacy bytes"));
    let rival = crate::db::PhysicalV3Kept {
        source: Sha256Digest::of_bytes(b"competing source digest").to_string(),
        ..kept.clone()
    };
    let store = fixture.store.clone();
    let expected = kept.clone();
    let change = rival.clone();
    crate::source_db_stage::ON_KEPT_ARCHIVE_ENCODE.with(|hook| {
        hook.replace(Some(Box::new(move || {
            let gate = store
                .try_acquire_publication_gate()
                .expect("competing writer during conversion");
            assert!(
                store
                    .swap_physical_v3_kept(&gate, vehicle, Some(&expected), Some(&change), false)
                    .expect("replace kept record")
            );
        })))
    });
    let (fixture, outcome) = split_handback(fixture, || {});
    assert!(matches!(outcome, HandbackPhysicalOutcome::Withheld(_)));
    assert_eq!(kept_record(&fixture), rival);
    assert_eq!(
        paths.each_ref().map(|path| std::fs::read(path).unwrap()),
        before
    );
    assert_only_the_recorded_pair(&fixture);

    assert!(
        fixture
            .store
            .swap_physical_v3_kept(&fixture.gate, vehicle, Some(&rival), Some(&kept), false)
            .expect("restore authenticated legacy record")
    );
    let Fixture {
        _temporary,
        store,
        binding,
        car,
        gate,
        cursor_key,
    } = fixture;
    drop(gate);
    let lock = HandbackRunFile::open(_temporary.path()).expect("run lock");
    let run = lock
        .try_acquire()
        .expect("try run lock")
        .expect("run lock held");
    let stop = std::sync::Arc::default();
    let clock = HandbackGateClock::new(&stop);
    crash_at("conversion-pair-written", || {
        let _ = publish_physical_handback(&store, &cursor_key, &run, &clock);
    });
    assert!(store.has_handback_candidates().expect("crashed marker"));
    assert_eq!(
        store.physical_v3_kept(vehicle).expect("kept after crash"),
        Some(kept)
    );
    assert_eq!(
        paths.each_ref().map(|path| std::fs::read(path).unwrap()),
        before
    );
    let gate = store.try_acquire_publication_gate().expect("startup gate");
    store
        .sweep_dead_handback_candidates(&run, &gate, handback_clock_ms().expect("clock"))
        .expect("startup sweep");
    drop(run);
    let fixture = Fixture {
        _temporary,
        store,
        binding,
        car,
        gate,
        cursor_key,
    };
    assert_only_the_recorded_pair(&fixture);

    let store = fixture.store.clone();
    let final_phase = std::rc::Rc::new(std::cell::Cell::new(false));
    let finalised = final_phase.clone();
    ON_CONVERSION_FINAL.with(|hook| {
        hook.replace(Some(Box::new(move || {
            assert!(matches!(
                store.try_acquire_publication_gate(),
                Err(StoreError::PublicationGateBusy)
            ));
            finalised.set(true);
        })))
    });
    let (fixture, outcome) = split_handback(fixture, || {});
    assert_eq!(outcome, published(PhysicalV3PublicationKind::Rotation));
    assert!(final_phase.get());
    assert!(kept_record(&fixture).archive.is_some());
    assert_only_the_recorded_pair(&fixture);
    PhysicalClient::bootstrap(&env, &fixture).expect("served after conversion restart");
}

/// An import's keep that crashes leaves no base (the record goes first,
/// never an older import's) or the new complete pair; the files it left are
/// removed by the next keep or handback.
#[test]
fn handback_kept_archive_import_keep_crash_points() {
    for point in ["candidate", "partial", "files", "swap"] {
        let fixture = fixture();
        let root = crate::private_tempdir().expect("stage root");
        publish_kept(&fixture, root.path(), "base", &base_with_positions(), None);
        let before = kept_record(&fixture);
        let history = base_with_positions();
        let projected = project_vehicle(&history, CAR).expect("projection");
        let mut stage = history_stage(root.path(), "next", &history);
        crash_at(point, || {
            keep_physical_source(
                &fixture.store,
                &fixture.gate,
                &fixture.binding,
                stage.stage_mut(),
                &projected.snapshot.drives,
                &projected.snapshot.charges,
            );
        });
        let after = fixture.store.physical_v3_kept(fixture.binding.vehicle_id).expect("record");
        match point {
            "swap" => {
                let after = after.expect("the new pair is named");
                assert_ne!(after.archive, before.archive);
                remove_superseded_kept_files(&fixture.store, fixture.binding.vehicle_id, Some(&after));
                assert_only_the_recorded_pair(&fixture);
            }
            _ => assert_eq!(after, None, "{point}: nothing to plan, never the older base"),
        }
        assert_eq!(
            reclaim_orphan_candidates(&fixture),
            usize::from(matches!(point, "candidate" | "partial")),
            "{point}"
        );
        let mut stage = history_stage(root.path(), "retry", &history);
        assert!(
            keep_physical_source(
                &fixture.store,
                &fixture.gate,
                &fixture.binding,
                stage.stage_mut(),
                &projected.snapshot.drives,
                &projected.snapshot.charges,
            )
            .is_some()
        );
        assert_only_the_recorded_pair(&fixture);
    }
}

/// A failed removal of the kept record is returned, and every file the
/// surviving record names stays, for an archive base and a legacy base.
#[test]
fn forget_kept_with_a_failed_removal_leaves_every_referenced_file() {
    for legacy in [false, true] {
        let (fixture, _root, _env) = planned_then_refused(true);
        if legacy {
            make_legacy(&fixture);
        }
        let before = kept_files(&fixture);
        let record = kept_record(&fixture);
        FAIL_KEPT_REMOVAL.with(|fail| fail.set(true));
        let outcome = forget_physical_kept(&fixture.store, &fixture.gate, fixture.binding.vehicle_id);
        assert!(outcome.is_err(), "the failed removal is returned");
        assert_eq!(kept_record(&fixture), record, "the record survives");
        assert_eq!(kept_files(&fixture), before, "every referenced file stays");
        assert_only_the_recorded_pair(&fixture);
    }
}

/// A store that still holds a legacy raw base backs up: the base is converted
/// to a kept archive under the backup's gate, the backup carries the archive,
/// and the restored store's changed handback publishes what an identical
/// store's does without a backup in between.
#[test]
fn backup_converts_a_legacy_replay_base_and_restores_it_working() {
    let (fixture, _root, _env) = planned_then_refused(true);
    let reference = clone_fixture(&fixture);
    make_legacy(&fixture);
    let Fixture { _temporary: temporary, store, binding, car, gate, .. } = fixture;
    drop(gate);
    let legacy = store.physical_v3_kept(binding.vehicle_id).expect("record").expect("kept");
    assert!(legacy.archive.is_none());

    let outside = crate::private_tempdir().expect("backup root");
    let backup = outside.path().join("backup");
    crate::data_recovery::create_data_backup(&store, &backup).expect("a legacy base backs up");
    let live = store.physical_v3_kept(binding.vehicle_id).expect("record").expect("kept");
    let archive = live.archive.as_ref().expect("converted before the snapshot");
    assert_eq!(live.stage, legacy.stage, "the same rows");
    let name = kept_archive_name(binding.vehicle_id, archive.generation);
    let directory = physical_kept_dir(&store);
    assert!(directory.join(&name).exists());
    assert!(!directory.join(".staging").join(format!("{}.sqlite", binding.vehicle_id)).exists());
    assert!(!legacy_kept_source_path(&store, binding.vehicle_id).exists());
    let carried = backup.join("data").join("packs").join("physical-kept").join(&name);
    assert!(carried.exists(), "the backup holds the archive");
    crate::data_recovery::verify_data_backup(&backup).expect("verify");

    let restored_root = outside.path().join("restored");
    crate::data_recovery::restore_data_backup(&backup, &restored_root).expect("restore");
    let key = std::fs::read(crate::legacy_owner_credentials::cursor_key_path(&restored_root))
        .expect("restored cursor key");
    let restored_store = HubStore::open_existing(&restored_root).expect("restored store");
    let restored_gate = restored_store.try_acquire_publication_gate().expect("gate");
    let restored = Fixture {
        _temporary: temporary,
        store: restored_store,
        binding,
        car,
        gate: restored_gate,
        cursor_key: CursorKey::from_bytes(key.as_slice().try_into().expect("32-byte key")),
    };
    assert_eq!(kept_record(&restored).archive.as_ref(), Some(archive));
    let after_restore = handback(&restored);
    let before_backup = handback(&reference);
    assert_eq!(after_restore, before_backup);
    // The restore signs under a fresh cursor key, so pack digests differ; the
    // changed sets' shapes do not.
    let shape = |fixture: &Fixture| -> Vec<(i64, i64, i64, i64)> {
        published_state(fixture)
            .2
            .into_iter()
            .map(|(ordinal, _, rows, bytes, roots)| (ordinal, rows, bytes, roots))
            .collect()
    };
    assert_eq!(shape(&restored), shape(&reference));
}

/// A conversion that fails (source sessions that no longer match their record)
/// refuses the backup, names the vehicle and the reason, publishes nothing,
/// and leaves the legacy pair and its record as they were.
#[test]
fn backup_refuses_when_the_legacy_conversion_fails() {
    let (fixture, _root, _env) = planned_then_refused(true);
    make_legacy(&fixture);
    let vehicle = fixture.binding.vehicle_id;
    let record = kept_record(&fixture);
    let stage_path = kept_stage_path(&fixture.store, vehicle);
    let bytes = std::fs::read(&stage_path).expect("legacy stage");
    let source_path = legacy_kept_source_path(&fixture.store, vehicle);
    let mut source = std::fs::read(&source_path).expect("legacy source");
    source.push(b' ');
    std::fs::write(&source_path, &source).expect("damaged source");
    let Fixture { _temporary: _keep, store, gate, .. } = fixture;
    drop(gate);

    let outside = crate::private_tempdir().expect("backup root");
    let backup = outside.path().join("backup");
    let error = crate::data_recovery::create_data_backup(&store, &backup)
        .expect_err("the failed conversion refuses the backup")
        .to_string();
    assert!(error.contains(&vehicle.to_string()), "{error}");
    assert!(error.contains("conversion failed"), "{error}");
    assert!(!backup.exists(), "nothing is published");
    assert_eq!(store.physical_v3_kept(vehicle).expect("record"), Some(record));
    assert_eq!(std::fs::read(&stage_path).expect("stage kept"), bytes);
    assert_eq!(std::fs::read(&source_path).expect("source kept"), source);
    let names: Vec<_> = std::fs::read_dir(physical_kept_dir(&store))
        .expect("kept directory")
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .collect();
    assert_eq!(names.len(), 1, "no archive pair was left behind");
}

/// A catalogue that refuses the record swap after the new pair is written
/// leaves no unnamed generation, the legacy pair and record intact, and the
/// same file set after repeated failed backups.
#[test]
fn backup_conversion_refused_at_the_swap_leaves_no_unnamed_generation() {
    let (fixture, _root, _env) = planned_then_refused(true);
    make_legacy(&fixture);
    let vehicle = fixture.binding.vehicle_id;
    let record = kept_record(&fixture);
    let Fixture { _temporary: _keep, store, gate, .. } = fixture;
    drop(gate);
    store
        .open()
        .expect("catalogue")
        .execute_batch(
            "CREATE TRIGGER refuse_kept_swap BEFORE UPDATE ON hub_metadata
             WHEN old.key LIKE '%kept%' BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .expect("refusal trigger");
    let listing = || -> Vec<String> {
        let mut names = Vec::new();
        for directory in [physical_kept_dir(&store), physical_kept_dir(&store).join(".staging")] {
            for entry in std::fs::read_dir(directory).expect("directory").flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                    names.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
        }
        names.sort();
        names
    };
    let before = listing();
    let outside = crate::private_tempdir().expect("backup root");
    for attempt in 0..2 {
        let backup = outside.path().join(format!("backup-{attempt}"));
        crate::data_recovery::create_data_backup(&store, &backup)
            .expect_err("the refused swap refuses the backup");
        assert!(!backup.exists(), "nothing is published");
        assert_eq!(store.physical_v3_kept(vehicle).expect("record"), Some(record.clone()));
        assert_eq!(listing(), before, "attempt {attempt} left a generation");
    }
}

/// An imported car's offer across the start of always-on recording: the head
/// planned beside the first unsealed Hub rows is served after a restart, the
/// recorder's seal refuses it, and the kept archive plans it again.
#[test]
fn imported_offer_survives_restart_and_is_replanned_after_the_always_on_seal() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("offered after the import");
    crate::db::begin_always_on_era(&fixture.store.open().expect("catalogue"), T - MINUTE)
        .expect("always-on start");
    let drive = HUB_ID_BASE + 1;
    hub_rows(&fixture, &[(drive, T, T + 10 * MINUTE)], &[(HUB_ID_BASE + 1, drive, T + 5 * MINUTE)]);
    assert!(matches!(handback(&fixture), HandbackPhysicalOutcome::Published(_)));

    let Fixture { _temporary, store, binding, car, gate, cursor_key } = fixture;
    drop(gate);
    drop(store);
    let store = HubStore::open_existing(_temporary.path()).expect("the store reopens");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let fixture = Fixture { _temporary, store, binding, car, gate, cursor_key };
    let env = paired(&fixture);
    PhysicalClient::bootstrap(&env, &fixture).expect("served after the restart");

    let sealed = crate::db::seal_always_on_coverage(
        &fixture.store.open().expect("catalogue"),
        T + HOUR,
        &Default::default(),
    )
    .expect("always-on seal");
    assert_eq!(sealed.sealed.len(), 1);
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE),
        "the head planned with the earlier coverage is refused"
    );
    assert!(matches!(handback(&fixture), HandbackPhysicalOutcome::Published(_)));
    let fresh = PhysicalClient::bootstrap(&env, &fixture).expect("offered again");
    assert!(fresh.mirror.drives.contains_key(&10), "the imported history stays");
    assert!(fresh.mirror.drives.contains_key(&drive), "with the recorded drive");
}

// Decode admission counts the decoded size (e99bd93f): a refused decode
// leaves the kept pair, the head and the scratch untouched and retries.
#[test]
fn seam_physical_route_handback_kept_decode_space_retries_without_import() {
    let (fixture, _root, env) = planned_then_refused(true);
    let kept = kept_record(&fixture);
    let decoded = kept.archive.as_ref().expect("archive").decoded_bytes;
    let files = kept_files(&fixture);
    let head = current_snapshot(&fixture);
    let staging = fixture.store.packs_dir().join(".staging");
    let scratch = || -> Vec<_> {
        let mut entries: Vec<_> = std::fs::read_dir(&staging)
            .into_iter().flatten().flatten().map(|entry| entry.file_name()).collect();
        entries.sort();
        entries
    };
    let before = scratch();
    assert!(decoded < 8 * 1024 * 1024, "fixture has a much larger stage cap");
    crate::source_db_stage::KEPT_DECODE_AVAILABLE.with(|space| space.set(Some(decoded - 1)));
    let (fixture, outcome) = split_handback(fixture, || {});
    assert!(matches!(outcome, HandbackPhysicalOutcome::Withheld(_)), "{outcome:?}");
    assert_eq!(kept_record(&fixture), kept);
    assert_eq!(kept_files(&fixture), files);
    assert_eq!(current_snapshot(&fixture), head);
    assert_eq!(scratch(), before, "no scratch remains");
    assert_eq!(PhysicalClient::bootstrap(&env, &fixture).err(), Some(axum::http::StatusCode::NOT_ACCEPTABLE));
    crate::source_db_stage::KEPT_DECODE_AVAILABLE.with(|space| space.set(Some(decoded + 1)));
    let (fixture, outcome) = split_handback(fixture, || {});
    crate::source_db_stage::KEPT_DECODE_AVAILABLE.with(|space| space.set(None));
    assert_eq!(outcome, published(PhysicalV3PublicationKind::Rotation));
    assert_ne!(current_snapshot(&fixture), head);
    assert_eq!(scratch(), before, "no scratch remains");
    PhysicalClient::bootstrap(&env, &fixture).expect("1.4 client fetches the new head");
}

/// Free bytes that hold a copy of the archive and its decoded stage above
/// the floor, and no new head.
fn room_to_decode_only(fixture: &Fixture) -> u64 {
    let archive = kept_record(fixture).archive.expect("an archive");
    let floor = SourceDbStage::kept_archive_floor(
        &physical_kept_dir(&fixture.store),
        &kept_archive_name(fixture.binding.vehicle_id, archive.generation),
    )
    .expect("the archive's floor");
    archive.bytes + archive.decoded_bytes + floor
}

fn decoded() -> bool {
    crate::hub_pack::verifications()
        .iter()
        .any(|verification| verification.place == "kept-archive-decode")
}

/// A handback whose plan is the served head's needs no room for a head,
/// also without recorded inputs (a store an earlier build last planned).
#[test]
fn handback_without_a_new_head_needs_only_room_to_decode() {
    let (fixture, _root, _env) = planned_then_refused(false);
    fixture
        .store
        .record_physical_v3_handback_plan(&fixture.gate, fixture.binding.vehicle_id, None)
        .expect("no recorded inputs");
    let head = current_snapshot(&fixture);
    HANDBACK_ROOM_AVAILABLE.set(Some(room_to_decode_only(&fixture)));
    let (fixture, outcome) = split_handback(fixture, || {});
    HANDBACK_ROOM_AVAILABLE.set(None);
    assert_eq!(outcome, published(PhysicalV3PublicationKind::Unchanged));
    assert!(decoded(), "planned in full");
    assert_eq!(current_snapshot(&fixture), head);
}

/// Room to decode the archive but not for the new head the plan needs:
/// refused by name before a pack of it is built.
#[test]
fn handback_short_of_head_room_refuses_before_the_build() {
    let (fixture, _root, _env) = planned_then_refused(true);
    let head = current_snapshot(&fixture);
    let packs = pack_count(&fixture.store);
    HANDBACK_ROOM_AVAILABLE.set(Some(room_to_decode_only(&fixture)));
    let (fixture, outcome) = split_handback(fixture, || {});
    HANDBACK_ROOM_AVAILABLE.set(None);
    match &outcome {
        HandbackPhysicalOutcome::Withheld(reason) => {
            assert!(reason.starts_with("insufficient_free_space: "), "{reason}");
            assert!(reason.contains("new head"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
    assert!(decoded(), "only the plan shows that a head is needed");
    assert_eq!(pack_count(&fixture.store), packs);
    assert_eq!(current_snapshot(&fixture), head);
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
}

/// Less than the decode itself needs: refused before anything is decoded.
#[test]
fn handback_short_of_decode_room_refuses_before_decoding() {
    let (fixture, _root, _env) = planned_then_refused(true);
    let head = current_snapshot(&fixture);
    HANDBACK_ROOM_AVAILABLE.set(Some(room_to_decode_only(&fixture) - 1));
    let (fixture, outcome) = split_handback(fixture, || {});
    HANDBACK_ROOM_AVAILABLE.set(None);
    match &outcome {
        HandbackPhysicalOutcome::Withheld(reason) => {
            assert!(reason.starts_with("insufficient_free_space: "), "{reason}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!decoded(), "no decode");
    assert_eq!(current_snapshot(&fixture), head);
}
