// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    sync::{Arc, Barrier},
};

use serde::{Deserialize, Serialize, ser::SerializeStruct};
use tempfile::tempdir;

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Row {
    label: String,
    ordinal: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ChargeRow {
    charging_process_id: i64,
    label: String,
}

fn limits() -> SourceDbStageLimits {
    SourceDbStageLimits {
        max_rows: 10,
        max_stage_bytes: 512 * 1024,
        minimum_free_bytes: 0,
    }
}

fn private_imports(temporary: &tempfile::TempDir) -> PathBuf {
    temporary.path().join("imports")
}

#[test]
fn direct_capture_recovery_only_reclaims_gate_owned_images_and_journals() {
    use std::os::unix::fs::{OpenOptionsExt, symlink};

    let root = crate::private_tempdir().unwrap();
    let store = crate::db::HubStore::initialize(root.path()).unwrap();
    let gate = store.try_acquire_publication_gate().unwrap();
    reclaim_direct_captures(&store, &gate).unwrap();
    let imports = store.imports_dir();
    let standalone = SourceDbStage::create_physical_v3(&imports, limits()).unwrap();
    let stage = SourceDbStage::create_direct_capture(&imports, limits()).unwrap();
    let staging = imports.join(STAGING_DIRECTORY);
    let file = stage.path.clone();
    let journal = file.with_extension("sqlite-journal");
    let write = |path: &Path| {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .unwrap()
    };
    write(&journal);
    let new_path = || staging.join(StageFileKind::DirectCapture.name());
    let linked = new_path();
    let alias = new_path();
    let broad = new_path();
    let directory = new_path();
    let bad_suffix = file.with_extension("sqlite.save");
    let bad_id = staging.join("direct-capture-v1-manual.sqlite");
    write(&broad);
    fs::set_permissions(&broad, fs::Permissions::from_mode(0o644)).unwrap();
    fs::create_dir(&directory).unwrap();
    write(&bad_suffix);
    write(&bad_id);
    symlink(&bad_suffix, &alias).unwrap();
    fs::hard_link(&bad_suffix, &linked).unwrap();
    // Another direct pass cannot obtain the guard until this one exits.
    assert!(store.try_acquire_publication_gate().is_err());
    drop(stage);
    drop(gate);
    let next = store.try_acquire_publication_gate().unwrap();
    reclaim_direct_captures(&store, &next).unwrap();
    reclaim_direct_captures(&store, &next).unwrap();
    assert!(!file.exists() && !journal.exists());
    for other in [
        &standalone.path,
        &linked,
        &alias,
        &broad,
        &directory,
        &bad_suffix,
        &bad_id,
    ] {
        assert!(other.exists(), "unexpected removal of {other:?}");
    }
    standalone.verify_path_identity().unwrap();
}

#[test]
fn grouped_stage_accounting_keeps_the_digest_order_without_a_scratch_sort() {
    use SourceDbStageTable::{Addresses, Cars, Positions, Updates};
    for (physical, expected) in [
        (
            false,
            "9c21b75afcbf6182eab88ed6f3ae6e30fb965c3bd75032bff2b2d96dcb420f26",
        ),
        (
            true,
            "540d09dd4f2687f9bc5f5fbe739521db3bd53c60205987afc1f6e52cd2e79e46",
        ),
    ] {
        let root = tempdir().unwrap();
        let mut stage = if physical {
            SourceDbStage::create_physical_v3(private_imports(&root), limits())
        } else {
            SourceDbStage::create(private_imports(&root), limits())
        }
        .unwrap();
        for (table, ordinal) in [
            (Updates, 9),
            (Positions, 8),
            (Cars, 1),
            (Addresses, 3),
            (Positions, 3),
        ] {
            stage
                .insert(
                    table,
                    i64::from(ordinal),
                    &Row {
                        label: "row".into(),
                        ordinal,
                    },
                )
                .unwrap();
        }
        let stats = stage.seal().unwrap();
        assert_eq!(
            stage.verified_table_counts(stats).unwrap(),
            [0, 0, 1, 0, 2, 0, 0, 1, 0, 0, 1]
        );
        assert_eq!(stage.sealed_content_digest().unwrap().to_string(), expected);
        let mut incorrect = stats;
        incorrect.payload_bytes += 1;
        assert!(matches!(
            stage.verified_table_counts(incorrect),
            Err(SourceDbStageError::PersistedAccountingMismatch { .. })
        ));
        incorrect = stats;
        incorrect.limits.max_rows = 4;
        assert!(matches!(
            stage.verified_table_counts(incorrect),
            Err(SourceDbStageError::PersistedBoundsExceeded)
        ));
        let plan = format!("EXPLAIN QUERY PLAN {STAGE_TABLE_ACCOUNTING_SQL}");
        let steps = stage
            .connection
            .prepare(&plan)
            .unwrap()
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(
            !steps.is_empty() && steps.iter().all(|step| !step.contains("TEMP B-TREE")),
            "{steps:?}"
        );
    }
}

#[test]
fn sealed_reopen_preserves_the_digest_and_rejects_persisted_accounting_mismatch() {
    let temporary = tempdir().expect("temp dir");
    let mut stage =
        SourceDbStage::create_physical_v3(private_imports(&temporary), limits()).expect("stage");
    stage
        .insert(
            SourceDbStageTable::Cars,
            1,
            &Row {
                label: "fixture".into(),
                ordinal: 1,
            },
        )
        .expect("row");
    stage.seal().expect("seal");
    let path = stage.path().to_owned();
    let digest = stage.sealed_content_digest().expect("reference digest");

    let reader = SourceDbStage::open_sealed(&path).expect("admission");
    assert_eq!(reader.sealed_content_digest().expect("digest"), digest);
    drop(reader);

    stage
        .connection
        .execute(
            "UPDATE stage_meta SET value='2' WHERE key=?1",
            [META_ROW_COUNT],
        )
        .expect("fixture accounting mismatch");
    assert!(matches!(
        SourceDbStage::open_sealed(&path),
        Err(SourceDbStageError::PersistedAccountingMismatch { .. })
    ));
}

#[test]
fn nearest_physical_position_handles_extreme_timestamps_and_ties() {
    use crate::{
        hub_pack::ProjectionFixedNumericV2_2,
        source_db_projection::SourceDbPositionPhysicalV2_2,
    };

    let temporary = tempdir().expect("temporary directory");
    let mut stage = SourceDbStage::create_physical_v3(private_imports(&temporary), limits())
        .expect("physical stage");
    let mut position: SourceDbPositionPhysicalV2_2 = serde_json::from_value(serde_json::json!({
        "id": 1,
        "car_id": 1,
        "date_pg_us": 0,
        "latitude_e6": ProjectionFixedNumericV2_2::Finite(0),
        "longitude_e6": ProjectionFixedNumericV2_2::Finite(0),
    }))
    .expect("physical position fixture");
    for (id, instant) in [(1, i64::MIN), (2, 2), (3, 0), (4, 0), (5, i64::MAX)] {
        position.id = id;
        position.date_pg_us = instant;
        stage
            .insert(SourceDbStageTable::Positions, id.into(), &position)
            .expect("stage position");
    }
    stage.seal().expect("seal");
    stage
        .edit_sealed::<SourceDbStageError>(|edit| {
            assert_eq!(edit.nearest_position(0)?, Some(3));
            assert_eq!(edit.nearest_position(1)?, Some(3));
            assert_eq!(edit.nearest_position(i64::MIN)?, Some(1));
            assert_eq!(edit.nearest_position(i64::MAX)?, Some(5));
            Ok(())
        })
        .expect("position lookup spans the full timestamp domain");
}

#[test]
fn stage_format_is_explicit_and_compatibility_remains_the_default() {
    let temporary = tempdir().expect("temp dir");
    let mut compatibility = SourceDbStage::create(temporary.path().join("compatibility"), limits())
        .expect("compatibility stage");
    assert_eq!(
        compatibility.format().expect("compatibility format"),
        SourceDbStageFormat::CompatibilityV2
    );
    assert!(matches!(
        compatibility
            .insert(
                SourceDbStageTable::GlobalSettings,
                1,
                &Row {
                    label: "physical".into(),
                    ordinal: 1,
                },
            )
            .expect_err("compatibility stage must reject physical roots"),
        SourceDbStageError::TableFormatMismatch { .. }
    ));

    let physical = SourceDbStage::create_physical_v3(temporary.path().join("physical"), limits())
        .expect("physical stage");
    assert_eq!(
        physical.format().expect("physical format"),
        SourceDbStageFormat::PhysicalV3
    );
}

#[test]
fn a_pre_format_sealed_stage_reopens_as_compatibility() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage
        .connection
        .execute("DELETE FROM stage_meta WHERE key = ?1", [META_FORMAT])
        .expect("remove new metadata to model an old stage");
    stage.seal().expect("seal old stage shape");
    let path = stage.path().to_owned();
    drop(stage);

    let reopened = SourceDbStage::open_sealed(path).expect("reopen old stage");
    assert_eq!(
        reopened.format().expect("default format"),
        SourceDbStageFormat::CompatibilityV2
    );
}

#[test]
fn encoding_workers_are_bounded() {
    assert_eq!(stage_encoding_worker_count_for(0), 1);
    assert_eq!(stage_encoding_worker_count_for(1), 1);
    assert_eq!(stage_encoding_worker_count_for(4), 4);
    assert_eq!(stage_encoding_worker_count_for(64), MAX_ENCODING_WORKERS);
}

#[derive(Clone)]
struct BarrierRow {
    barrier: Arc<Barrier>,
    ordinal: u32,
}

impl Serialize for BarrierRow {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.barrier.wait();
        let mut row = serializer.serialize_struct("BarrierRow", 1)?;
        row.serialize_field("ordinal", &self.ordinal)?;
        row.end()
    }
}

#[test]
fn parallel_encoding_uses_multiple_workers_and_keeps_input_order() {
    let barrier = Arc::new(Barrier::new(2));
    let rows = vec![
        (
            2,
            BarrierRow {
                barrier: Arc::clone(&barrier),
                ordinal: 2,
            },
        ),
        (
            1,
            BarrierRow {
                barrier,
                ordinal: 1,
            },
        ),
    ];
    let encoded = encode_rows_parallel(rows, 2).expect("parallel encoding");
    assert_eq!(
        encoded.iter().map(|row| row.0).collect::<Vec<_>>(),
        vec![2, 1]
    );
}

#[test]
fn parallel_insert_preserves_deterministic_stored_order() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage
        .insert_page_parallel(
            SourceDbStageTable::Cars,
            vec![
                (
                    3,
                    Row {
                        label: "c".into(),
                        ordinal: 3,
                    },
                ),
                (
                    1,
                    Row {
                        label: "a".into(),
                        ordinal: 1,
                    },
                ),
                (
                    2,
                    Row {
                        label: "b".into(),
                        ordinal: 2,
                    },
                ),
            ],
        )
        .expect("insert");
    stage.seal().expect("seal");
    let page = stage
        .page::<Row>(SourceDbStageTable::Cars, 0, 10)
        .expect("page");
    assert_eq!(
        page.rows
            .iter()
            .map(|row| row.source_id)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn schema_commit_fault_never_creates_a_readable_sealed_stage() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let temporary = tempdir().expect("temp dir");
    let imports = private_imports(&temporary);
    let error = {
        let _fault = inject(DurabilityFaultPoint::StageSchemaCommit);
        SourceDbStage::create(&imports, limits()).expect_err("schema commit fault")
    };
    assert!(matches!(error, SourceDbStageError::Durability(_)));

    let staging = imports.join(STAGING_DIRECTORY);
    let candidates = fs::read_dir(&staging)
        .expect("staging directory")
        .map(|entry| entry.expect("stage entry").path())
        .collect::<Vec<_>>();
    assert_eq!(candidates.len(), 1, "failed schema remains recoverable");
    assert!(matches!(
        SourceDbStage::open_sealed(&candidates[0]),
        Err(SourceDbStageError::MissingMetadata(META_STATE))
    ));
}

#[test]
fn page_commit_fault_rolls_back_rows_and_accounting() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let row = Row {
        label: "candidate".into(),
        ordinal: 1,
    };
    let error = {
        let _fault = inject(DurabilityFaultPoint::StagePageCommit);
        stage
            .insert(SourceDbStageTable::Cars, 1, &row)
            .expect_err("page commit fault")
    };
    assert!(matches!(error, SourceDbStageError::Durability(_)));
    assert_eq!(stage.stats().expect("rolled back stats").row_count, 0);

    stage
        .insert(SourceDbStageTable::Cars, 1, &row)
        .expect("retry page");
    stage.seal().expect("seal retry");
    let page = stage
        .page::<Row>(SourceDbStageTable::Cars, 0, 10)
        .expect("committed page");
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].value, row);
}

#[test]
fn seal_commit_fault_leaves_the_stage_open_for_retry() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let error = {
        let _fault = inject(DurabilityFaultPoint::StageSealCommit);
        stage.seal().expect_err("seal commit fault")
    };
    assert!(matches!(error, SourceDbStageError::Durability(_)));
    assert_eq!(
        stage.stats().expect("open stats").state,
        SourceDbStageState::Open
    );
    assert_eq!(
        stage.seal().expect("seal retry").state,
        SourceDbStageState::Sealed
    );
}

#[test]
fn discard_faults_preserve_or_remove_only_the_admitted_stage() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let temporary = tempdir().expect("temp dir");
    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let path = stage.path().to_path_buf();
    let error = {
        let _fault = inject(DurabilityFaultPoint::StageDiscardUnlink);
        stage.discard().expect_err("unlink fault")
    };
    assert!(matches!(error, SourceDbStageError::Durability(_)));
    assert!(path.is_file(), "pre-unlink fault preserves stage");

    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let removed_path = stage.path().to_path_buf();
    let error = {
        let _fault = inject(DurabilityFaultPoint::StageDiscardDirectoryFsync);
        stage.discard().expect_err("directory fsync fault")
    };
    assert!(matches!(error, SourceDbStageError::Durability(_)));
    assert!(
        matches!(fs::symlink_metadata(&removed_path), Err(source) if source.kind() == std::io::ErrorKind::NotFound),
        "post-unlink fault never restores a different path"
    );
}

struct PanickingRow;

impl Serialize for PanickingRow {
    fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        panic!("test worker panic");
    }
}

#[test]
fn parallel_encoding_reports_worker_panics() {
    let error = encode_rows_parallel(vec![(1, PanickingRow)], 1).expect_err("panic error");
    assert!(matches!(error, SourceDbStageError::EncodingWorkerPanicked));
}

#[test]
fn stages_typed_rows_in_private_paths_and_pages_only_when_sealed() {
    let temporary = tempdir().expect("temp dir");
    let imports = temporary.path().join("imports");
    let mut stage = SourceDbStage::create(&imports, limits()).expect("stage");
    let path = stage.path().to_path_buf();
    assert_eq!(
        fs::metadata(&imports)
            .expect("imports mode")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(imports.join(STAGING_DIRECTORY))
            .expect("staging mode")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&path)
            .expect("stage mode")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    stage
        .insert(
            SourceDbStageTable::Positions,
            1,
            &Row {
                label: "first".to_owned(),
                ordinal: 1,
            },
        )
        .expect("first row");
    stage
        .insert(
            SourceDbStageTable::Positions,
            2,
            &Row {
                label: "second".to_owned(),
                ordinal: 2,
            },
        )
        .expect("second row");
    stage
        .insert(
            SourceDbStageTable::Positions,
            3,
            &Row {
                label: "third".to_owned(),
                ordinal: 3,
            },
        )
        .expect("third row");
    stage
        .insert(
            SourceDbStageTable::Charges,
            11,
            &ChargeRow {
                charging_process_id: 7,
                label: "first sample".to_owned(),
            },
        )
        .expect("first sample");
    stage
        .insert(
            SourceDbStageTable::Charges,
            12,
            &ChargeRow {
                charging_process_id: 7,
                label: "second sample".to_owned(),
            },
        )
        .expect("second sample");
    assert!(matches!(
        stage.page::<Row>(SourceDbStageTable::Positions, 0, 2),
        Err(SourceDbStageError::StageNotSealed)
    ));

    let stats = stage.seal().expect("sealed");
    assert_eq!(stats.state, SourceDbStageState::Sealed);
    assert_eq!(stats.row_count, 5);
    stage.verify_integrity().expect("integrity");
    let first = stage
        .page::<Row>(SourceDbStageTable::Positions, 0, 2)
        .expect("first page");
    assert_eq!(
        first
            .rows
            .iter()
            .map(|row| row.source_id)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(first.next_after_id, Some(2));
    let second = stage
        .page::<Row>(
            SourceDbStageTable::Positions,
            first.next_after_id.expect("cursor"),
            2,
        )
        .expect("second page");
    assert_eq!(
        second
            .rows
            .iter()
            .map(|row| row.source_id)
            .collect::<Vec<_>>(),
        [3]
    );
    assert_eq!(second.next_after_id, None);
    assert_eq!(
        stage
            .get::<ChargeRow>(SourceDbStageTable::Charges, 11)
            .expect("sample lookup")
            .expect("sample"),
        ChargeRow {
            charging_process_id: 7,
            label: "first sample".to_owned(),
        }
    );
    let samples = stage
        .charge_samples_for_process::<ChargeRow>(7, 0, 1)
        .expect("sample page");
    assert_eq!(samples.rows.len(), 1);
    assert_eq!(samples.rows[0].source_id, 11);
    assert_eq!(samples.next_after_id, Some(11));
    assert!(matches!(
        stage.insert(
            SourceDbStageTable::Positions,
            4,
            &Row {
                label: "forbidden".to_owned(),
                ordinal: 4,
            }
        ),
        Err(SourceDbStageError::StageSealed)
    ));
    drop(stage);

    let mut reopened = SourceDbStage::open_sealed(path).expect("reopened sealed");
    assert_eq!(reopened.stats().expect("stats").row_count, 5);
    assert!(matches!(
        reopened.insert(
            SourceDbStageTable::Positions,
            4,
            &Row {
                label: "forbidden".to_owned(),
                ordinal: 4,
            }
        ),
        Err(SourceDbStageError::StageReadOnly)
    ));
}

#[test]
fn charge_sample_page_uses_process_index() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage
        .insert(
            SourceDbStageTable::Charges,
            11,
            &ChargeRow {
                charging_process_id: 7,
                label: "wanted".to_owned(),
            },
        )
        .expect("wanted charge");
    stage
        .insert(
            SourceDbStageTable::Charges,
            12,
            &ChargeRow {
                charging_process_id: 8,
                label: "other".to_owned(),
            },
        )
        .expect("other charge");
    stage.seal().expect("sealed");

    let sql = format!("EXPLAIN QUERY PLAN {CHARGE_SAMPLES_PAGE_SQL}");
    let mut statement = stage.connection.prepare(&sql).expect("plan statement");
    let plan = statement
        .query_map(rusqlite::params![7_i64, 0_i64, 2_i64], |row| {
            row.get::<_, String>(3)
        })
        .expect("plan query")
        .collect::<Result<Vec<_>, _>>()
        .expect("plan rows");
    assert!(
        plan.iter()
            .any(|detail| detail.contains("USING INDEX stage_charge_samples_by_process")),
        "unexpected charge-sample plan: {plan:?}"
    );
}

#[test]
fn rejects_bound_overrun_duplicate_ids_and_non_object_rows() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(
        private_imports(&temporary),
        SourceDbStageLimits {
            max_rows: 1,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("stage");
    let first = Row {
        label: "one".to_owned(),
        ordinal: 1,
    };
    stage
        .insert(SourceDbStageTable::Cars, 1, &first)
        .expect("one row");
    assert!(matches!(
        stage.insert(SourceDbStageTable::Cars, 2, &first),
        Err(SourceDbStageError::RowLimitExceeded { maximum: 1 })
    ));

    let temporary = tempdir().expect("temp dir");
    let mut byte_limited = SourceDbStage::create(
        private_imports(&temporary),
        SourceDbStageLimits {
            max_rows: 2,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("stage");
    let too_large = Row {
        label: "x".repeat(128 * 1024),
        ordinal: 1,
    };
    assert!(matches!(
        byte_limited.insert(SourceDbStageTable::Cars, 1, &too_large),
        Err(SourceDbStageError::PayloadByteLimitExceeded { .. })
    ));
    assert!(matches!(
        byte_limited.insert(SourceDbStageTable::Cars, 0, &first),
        Err(SourceDbStageError::InvalidSourceId)
    ));
    assert!(matches!(
        byte_limited.insert(SourceDbStageTable::Cars, 1, &"scalar"),
        Err(SourceDbStageError::RowMustBeJsonObject)
    ));
    byte_limited
        .insert(SourceDbStageTable::Cars, 1, &first)
        .expect("row");
    assert!(matches!(
        byte_limited.insert(SourceDbStageTable::Cars, 1, &first),
        Err(SourceDbStageError::DuplicateSourceId { .. })
    ));
}

#[test]
fn refuses_open_or_symlinked_stages_as_complete_snapshots() {
    let temporary = tempdir().expect("temp dir");
    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let path = stage.path().to_path_buf();
    drop(stage);
    assert!(matches!(
        SourceDbStage::open_sealed(&path),
        Err(SourceDbStageError::StageNotSealed)
    ));

    let target = temporary.path().join("target.sqlite");
    fs::write(&target, b"not a stage").expect("target");
    let link = path.parent().expect("stage parent").join("link.sqlite");
    std::os::unix::fs::symlink(&target, &link).expect("link");
    assert!(matches!(
        SourceDbStage::open_sealed(link),
        Err(SourceDbStageError::SymlinkPath(_))
    ));
}

#[test]
fn rejects_insecure_existing_directories_without_changing_their_modes() {
    for mode in [0o755, 0o770] {
        let temporary = tempdir().expect("temp dir");
        let imports = temporary.path().join("imports");
        fs::create_dir(&imports).expect("imports");
        fs::set_permissions(&imports, fs::Permissions::from_mode(mode)).expect("insecure mode");

        assert!(matches!(
            SourceDbStage::create(&imports, limits()),
            Err(SourceDbStageError::InsecurePermissions {
                expected: 0o700,
                actual,
                ..
            }) if actual == mode
        ));
        assert_eq!(
            fs::metadata(&imports)
                .expect("imports metadata")
                .permissions()
                .mode()
                & 0o777,
            mode
        );
    }

    let temporary = tempdir().expect("temp dir");
    let imports = temporary.path().join("imports");
    fs::create_dir(&imports).expect("imports");
    fs::set_permissions(&imports, fs::Permissions::from_mode(0o700)).expect("private imports");
    let staging = imports.join(STAGING_DIRECTORY);
    fs::create_dir(&staging).expect("staging");
    fs::set_permissions(&staging, fs::Permissions::from_mode(0o770))
        .expect("insecure staging mode");
    assert!(matches!(
        SourceDbStage::create(&imports, limits()),
        Err(SourceDbStageError::InsecurePermissions {
            expected: 0o700,
            actual: 0o770,
            ..
        })
    ));
    assert_eq!(
        fs::metadata(staging)
            .expect("staging metadata")
            .permissions()
            .mode()
            & 0o777,
        0o770
    );
}

#[test]
fn rejects_insecure_existing_stage_files_without_changing_their_modes() {
    for mode in [0o644, 0o622] {
        let temporary = tempdir().expect("temp dir");
        let mut stage =
            SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
        stage.seal().expect("sealed");
        let path = stage.path().to_path_buf();
        drop(stage);
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("insecure stage mode");

        assert!(matches!(
            SourceDbStage::open_sealed(&path),
            Err(SourceDbStageError::InsecurePermissions {
                expected: 0o600,
                actual,
                ..
            }) if actual == mode
        ));
        assert_eq!(
            fs::metadata(path)
                .expect("stage metadata")
                .permissions()
                .mode()
                & 0o777,
            mode
        );
    }
}

#[test]
fn rejects_hard_linked_stage_files() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage.seal().expect("sealed");
    let path = stage.path().to_path_buf();
    drop(stage);
    let second_link = path.with_extension("retained-link");
    fs::hard_link(&path, second_link).expect("second hard link");

    assert!(matches!(
        SourceDbStage::open_sealed(path),
        Err(SourceDbStageError::UnexpectedLinkCount { actual: 2, .. })
    ));
}

#[test]
fn rejects_stage_replacement_between_secure_and_sqlite_open() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage.seal().expect("sealed");
    let path = stage.path().to_path_buf();
    let original = path.with_extension("original");
    drop(stage);

    let error = SourceDbStage::open_sealed_with_hook(&path, || {
        fs::rename(&path, &original).expect("retain original inode");
        fs::copy(&original, &path).expect("replacement copy");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private replacement");
    }, true)
    .expect_err("identity mismatch");
    assert!(matches!(
        error,
        SourceDbStageError::StagePathIdentityChanged(ref changed) if changed == &path
    ));
}

#[test]
fn sealed_sqlite_connection_reads_the_admitted_descriptor_after_path_replacement() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage.seal().expect("sealed");
    let path = stage.path().to_path_buf();
    drop(stage);

    let stage_path = ensure_private_stage_path(&path).expect("secure stage path");
    let (descriptor, _) = open_private_stage_file(&stage_path, false).expect("stage fd");
    let original = path.with_extension("descriptor-original");
    fs::rename(&path, &original).expect("retain admitted inode");
    fs::write(&path, b"not a SQLite database").expect("replacement");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private replacement");

    let connection = open_read_only_sqlite_from_descriptor(&descriptor).expect("fd SQLite");
    let state: String = connection
        .query_row(
            "SELECT value FROM stage_meta WHERE key = 'state'",
            [],
            |row| row.get(0),
        )
        .expect("query admitted stage inode");
    assert_eq!(state, SourceDbStageState::Sealed.as_str());
}

#[test]
fn rejects_symlink_in_an_intermediate_stage_directory_component() {
    let temporary = tempdir().expect("temp dir");
    let real_root = temporary.path().join("real-root");
    fs::create_dir(&real_root).expect("real root");
    let mut stage = SourceDbStage::create(real_root.join("imports"), limits()).expect("stage");
    stage.seal().expect("sealed");
    let path = stage.path().to_path_buf();
    let file_name = path.file_name().expect("file name").to_os_string();
    drop(stage);

    let alias = temporary.path().join("root-alias");
    std::os::unix::fs::symlink(&real_root, &alias).expect("intermediate symlink");
    let aliased_path = alias
        .join("imports")
        .join(STAGING_DIRECTORY)
        .join(file_name);
    assert!(matches!(
        SourceDbStage::open_sealed(aliased_path),
        Err(SourceDbStageError::SecureOpen { .. })
    ));
}

#[test]
fn rejects_stage_directory_replacement_between_secure_and_sqlite_open() {
    let temporary = tempdir().expect("temp dir");
    let mut stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    stage.seal().expect("sealed");
    let path = stage.path().to_path_buf();
    let staging = path.parent().expect("staging directory").to_path_buf();
    let displaced = staging.with_extension("original-directory");
    let file_name = path.file_name().expect("stage file").to_os_string();
    drop(stage);

    let error = SourceDbStage::open_sealed_with_hook(&path, || {
        fs::rename(&staging, &displaced).expect("retain original directory");
        fs::create_dir(&staging).expect("replacement directory");
        fs::set_permissions(&staging, fs::Permissions::from_mode(0o700))
            .expect("private replacement directory");
        let replacement = staging.join(&file_name);
        fs::copy(displaced.join(&file_name), &replacement).expect("replacement stage");
        fs::set_permissions(replacement, fs::Permissions::from_mode(0o600))
            .expect("private replacement stage");
    }, true)
    .expect_err("directory identity mismatch");
    assert!(matches!(
        error,
        SourceDbStageError::DirectoryIdentityChanged(ref changed) if changed == &staging
    ));
}

#[test]
fn discards_only_its_exact_private_stage_file() {
    let temporary = tempdir().expect("temp dir");
    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let path = stage.path().to_path_buf();
    let staging = path.parent().expect("staging directory").to_path_buf();
    stage.discard().expect("discard");
    assert!(
        matches!(fs::symlink_metadata(path), Err(error) if error.kind() == std::io::ErrorKind::NotFound)
    );
    assert!(staging.is_dir());
}

#[test]
fn discard_rechecks_identity_and_preserves_a_racing_replacement() {
    let temporary = tempdir().expect("temp dir");
    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let path = stage.path().to_path_buf();
    let original = path.with_extension("retained-original");

    let error = stage
        .discard_with_hook(|| {
            fs::rename(&path, &original).expect("retain original stage");
            fs::write(&path, b"replacement must survive").expect("replacement");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .expect("private replacement");
        })
        .expect_err("racing replacement rejected");
    assert!(matches!(
        error,
        SourceDbStageError::StagePathIdentityChanged(ref changed) if changed == &path
    ));
    assert_eq!(
        fs::read(&path).expect("replacement remains"),
        b"replacement must survive"
    );
    assert!(original.is_file(), "original stage was not deleted by path");
}

#[test]
fn discard_rejects_parent_replacement_and_preserves_both_directories() {
    let temporary = tempdir().expect("temp dir");
    let stage = SourceDbStage::create(private_imports(&temporary), limits()).expect("stage");
    let path = stage.path().to_path_buf();
    let staging = path.parent().expect("staging directory").to_path_buf();
    let displaced = staging.with_extension("discard-original-directory");
    let file_name = path.file_name().expect("stage file").to_os_string();

    let error = stage
        .discard_with_hook(|| {
            fs::rename(&staging, &displaced).expect("retain original directory");
            fs::create_dir(&staging).expect("replacement staging directory");
            fs::set_permissions(&staging, fs::Permissions::from_mode(0o700))
                .expect("private replacement directory");
            let replacement = staging.join(&file_name);
            fs::write(&replacement, b"replacement must survive").expect("replacement file");
            fs::set_permissions(replacement, fs::Permissions::from_mode(0o600))
                .expect("private replacement");
        })
        .expect_err("racing directory replacement rejected");
    assert!(matches!(
        error,
        SourceDbStageError::DirectoryIdentityChanged(ref changed) if changed == &staging
    ));
    assert_eq!(
        fs::read(staging.join(&file_name)).expect("replacement remains"),
        b"replacement must survive"
    );
    assert!(
        displaced.join(file_name).is_file(),
        "original stage remains in its retained directory"
    );
}

#[test]
fn refuses_to_consume_the_host_disk_reserve() {
    let temporary = tempdir().expect("temp dir");
    let result = SourceDbStage::create(
        private_imports(&temporary),
        SourceDbStageLimits {
            max_rows: 1,
            max_stage_bytes: MIN_STAGE_BYTES,
            minimum_free_bytes: u64::MAX - MIN_STAGE_BYTES,
        },
    );
    assert!(matches!(
        result,
        Err(SourceDbStageError::InsufficientFreeSpace { .. })
    ));
}

#[test]
fn source_db_single_pass_stage_bytes_and_sealed_digest_match_the_two_pass_reference() {
    use crate::import::source_db::canonical_json::tests::position;
    let temporary = tempdir().expect("temp dir");
    let positions = vec![(11, position(true)), (12, position(false))];
    let car = Row {
        label: "fixture \"car\"".into(),
        ordinal: 1,
    };

    let mut single =
        SourceDbStage::create_physical_v3(temporary.path().join("single"), limits())
            .expect("single stage");
    single
        .insert(SourceDbStageTable::Cars, 1, &car)
        .expect("car");
    single
        .insert_page_parallel(SourceDbStageTable::Positions, positions.clone())
        .expect("positions");
    single.seal().expect("seal single");

    let reference_json = |value: &dyn erased_reference::Encode| value.two_pass();
    let mut reference =
        SourceDbStage::create_physical_v3(temporary.path().join("reference"), limits())
            .expect("reference stage");
    reference
        .insert_encoded_json_page(SourceDbStageTable::Cars, [(1, reference_json(&car))])
        .expect("reference car");
    reference
        .insert_encoded_json_page(
            SourceDbStageTable::Positions,
            positions
                .iter()
                .map(|(id, row)| (*id, reference_json(row)))
                .collect::<Vec<_>>(),
        )
        .expect("reference positions");
    reference.seal().expect("seal reference");

    for table in [SourceDbStageTable::Cars, SourceDbStageTable::Positions] {
        let stored = |stage: &SourceDbStage| {
            stage
                .connection
                .prepare(
                    "SELECT source_id, row_json, encoded_bytes FROM stage_rows
                      WHERE table_name = ?1 ORDER BY source_id",
                )
                .expect("prepare")
                .query_map([table.as_str()], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .expect("query")
                .collect::<Result<Vec<_>, _>>()
                .expect("rows")
        };
        assert_eq!(stored(&single), stored(&reference), "{}", table.as_str());
    }
    assert_eq!(
        single.stats().expect("stats").payload_bytes,
        reference.stats().expect("stats").payload_bytes
    );
    assert_eq!(
        single.sealed_content_digest().expect("single digest"),
        reference.sealed_content_digest().expect("reference digest")
    );
}

mod erased_reference {
    /// The encoding every stage row used before the single pass: a full
    /// `serde_json::Value`, then its compact bytes.
    pub(super) trait Encode {
        fn two_pass(&self) -> String;
    }

    impl<T: serde::Serialize> Encode for T {
        fn two_pass(&self) -> String {
            let value = serde_json::to_value(self).expect("to_value");
            assert!(value.is_object());
            serde_json::to_string(&value).expect("to_string")
        }
    }
}

/// Review finding: a stage reserved its whole cap when it opened, so a small
/// capture under a valid cap larger than the free space (64 GiB with 40 GiB
/// free) was refused after the source had already been read. It opens with
/// its first allocation and the floor; no volume holds this cap.
#[test]
fn a_small_capture_opens_under_a_cap_larger_than_the_volume() {
    let temporary = tempdir().expect("temp dir");
    let limits = SourceDbStageLimits {
        max_rows: 10,
        max_stage_bytes: 1 << 62,
        minimum_free_bytes: 0,
    };
    let mut stage = SourceDbStage::create_physical_v3(private_imports(&temporary), limits)
        .expect("a small capture opens under a generous cap");
    let row = Row {
        label: "small".into(),
        ordinal: 1,
    };
    stage
        .insert(SourceDbStageTable::Cars, 1, &row)
        .expect("a page within the room");
    let sealed = stage.seal().expect("seal");
    assert_eq!(sealed.row_count, 1);
    assert_eq!(sealed.limits.max_stage_bytes, 1 << 62);
}

/// The review's figures (a 64 GiB cap, 40 GiB free, a 512 MiB floor) open a
/// stage; each page is then admitted with the room it takes and the floor,
/// and a page the volume cannot take is refused without being written.
#[test]
fn every_stage_page_is_admitted_with_the_room_it_takes() {
    struct Available;
    impl Drop for Available {
        fn drop(&mut self) {
            STAGE_AVAILABLE.with(|space| space.set(None));
        }
    }
    let _reset = Available;
    let temporary = tempdir().expect("temp dir");
    let floor = 512 << 20;
    STAGE_AVAILABLE.with(|space| space.set(Some(40 << 30)));
    let mut stage = SourceDbStage::create_physical_v3(
        private_imports(&temporary),
        SourceDbStageLimits {
            max_rows: 10,
            max_stage_bytes: 64 << 30,
            minimum_free_bytes: floor,
        },
    )
    .expect("a 64 GiB cap opens with 40 GiB free");
    let row = |ordinal| Row {
        label: "page".into(),
        ordinal,
    };
    stage
        .insert(SourceDbStageTable::Cars, 1, &row(1))
        .expect("room for the page");
    STAGE_AVAILABLE.with(|space| space.set(Some(floor + 1024)));
    assert!(matches!(
        stage.insert(SourceDbStageTable::Cars, 2, &row(2)),
        Err(SourceDbStageError::InsufficientFreeSpace { required, available })
            if required > floor && available == floor + 1024
    ));
    assert_eq!(stage.stats().expect("stats").row_count, 1, "the refused page is not written");
    STAGE_AVAILABLE.with(|space| space.set(Some(floor + MIN_STAGE_BYTES - 1)));
    assert!(matches!(
        SourceDbStage::create_physical_v3(
            temporary.path().join("second"),
            SourceDbStageLimits {
                max_rows: 10,
                max_stage_bytes: 64 << 30,
                minimum_free_bytes: floor,
            },
        ),
        Err(SourceDbStageError::InsufficientFreeSpace { .. })
    ));
}

/// Finding: a charge page whose rows land all over the existing
/// charge-sample index makes SQLite journal thousands of existing 4 KiB index
/// pages in one transaction, far beyond an allowance of twice the payload
/// plus a little per row, so the page could eat into the free-space floor.
/// Every page's admission must cover what its transaction really writes: the
/// rollback journal just before the commit plus the file's growth.
#[test]
fn a_charge_page_is_admitted_with_the_index_pages_it_journals() {
    let temporary = tempdir().expect("temp dir");
    let existing: i64 = 300_000;
    let mut stage = SourceDbStage::create_physical_v3(
        private_imports(&temporary),
        SourceDbStageLimits {
            max_rows: u64::MAX,
            max_stage_bytes: 1 << 34,
            minimum_free_bytes: 0,
        },
    )
    .expect("stage");
    let charge = |process: i64| ChargeRow {
        charging_process_id: process,
        label: String::new(),
    };
    // The index in process order, as a capture that read the charges in
    // source order leaves it.
    for start in (1..=existing).step_by(10_000) {
        let page = (start..start + 10_000).map(|id| (id, charge(id)));
        stage
            .insert_page(SourceDbStageTable::Charges, page)
            .expect("existing charges");
    }
    STAGE_PAGE_WRITES.with(|writes| writes.borrow_mut().clear());
    // Appended rows (new source ids) whose processes are spread over the
    // whole existing index: every row lands on another index leaf.
    let scattered = 3_000_i64;
    let page = (0..scattered).map(|n| (existing + 1 + n, charge(1 + n * (existing / scattered))));
    stage
        .insert_page(SourceDbStageTable::Charges, page)
        .expect("scattered charges");
    let write = STAGE_PAGE_WRITES.with(|writes| writes.borrow().last().copied().expect("the page was committed"));
    let written = write.journal_bytes + write.file_after.saturating_sub(write.file_before);
    assert!(
        write.journal_bytes > 1000 * 4096,
        "the page journals thousands of existing pages: {write:?}"
    );
    assert!(
        write.admitted >= written,
        "admitted {} for a page that wrote {written} ({write:?})",
        write.admitted
    );
    // Rows in source order stay within their admission too.
    STAGE_PAGE_WRITES.with(|writes| writes.borrow_mut().clear());
    let page = (0..10_000_i64).map(|n| (existing + scattered + 1 + n, charge(existing + 1 + n)));
    stage
        .insert_page(SourceDbStageTable::Charges, page)
        .expect("ordered charges");
    let write = STAGE_PAGE_WRITES.with(|writes| writes.borrow().last().copied().expect("committed"));
    assert!(write.admitted >= write.journal_bytes + write.file_after.saturating_sub(write.file_before));
}

#[test]
fn sealed_edit_reserves_the_rollback_journal_before_touching_an_overlap() {
    struct Available;
    impl Drop for Available {
        fn drop(&mut self) {
            STAGE_AVAILABLE.with(|space| space.set(None));
        }
    }
    let _reset = Available;
    let tmp = tempdir().unwrap();
    let floor = 2 << 20;
    let limits = SourceDbStageLimits {
        minimum_free_bytes: floor,
        ..limits()
    };
    let mut stage = SourceDbStage::create_physical_v3(private_imports(&tmp), limits).unwrap();
    stage
        .insert(
            SourceDbStageTable::Cars,
            1,
            &Row {
                label: "x".repeat(380 * 1024),
                ordinal: 1,
            },
        )
        .unwrap();
    stage.seal().unwrap();
    let bytes = stage.file_bytes().unwrap();
    assert!(bytes > limits.max_stage_bytes * 3 / 4);
    let digest = stage.sealed_content_digest().unwrap();
    // The working copy fits. Even a shrinking edit must journal the original pages.
    STAGE_AVAILABLE.with(|space| space.set(Some(floor + 4096)));
    let called = std::cell::Cell::new(false);
    let result = stage.edit_sealed::<SourceDbStageError>(|edit| {
        called.set(true);
        edit.delete(SourceDbStageTable::Cars, 1)
    });
    assert!(
        matches!(result,Err(SourceDbStageError::InsufficientFreeSpace{required,available}) if required>=bytes+floor && available==floor+4096),
        "the edit must reserve its journal: {result:?}"
    );
    assert!(!called.get());
    assert_eq!(stage.sealed_content_digest().unwrap(), digest);
    STAGE_AVAILABLE.with(|space| space.set(Some(floor + 8 * 1024 * 1024)));
    stage
        .edit_sealed::<SourceDbStageError>(|edit| edit.delete(SourceDbStageTable::Cars, 1))
        .unwrap();
    assert_ne!(stage.sealed_content_digest().unwrap(), digest);
}

#[test]
fn sealed_edit_limits_growth_to_room_beyond_the_journal_and_rechecks_on_retry() {
    struct Available;
    impl Drop for Available {
        fn drop(&mut self) {
            STAGE_AVAILABLE.with(|space| space.set(None));
        }
    }
    let _reset = Available;
    let tmp = tempdir().unwrap();
    let floor = 2 << 20;
    let limits = SourceDbStageLimits {
        max_stage_bytes: 4 << 30,
        minimum_free_bytes: floor,
        ..limits()
    };
    let mut stage = SourceDbStage::create_physical_v3(private_imports(&tmp), limits).unwrap();
    stage
        .insert(
            SourceDbStageTable::Cars,
            1,
            &Row {
                label: "one".into(),
                ordinal: 1,
            },
        )
        .unwrap();
    stage.seal().unwrap();
    let bytes = stage.file_bytes().unwrap();
    let digest = stage.sealed_content_digest().unwrap();
    let row = Row {
        label: "y".repeat(320 * 1024),
        ordinal: 2,
    };
    // Find the actual admission bound. Give the main file only one extra page.
    STAGE_AVAILABLE.with(|space| space.set(Some(floor)));
    let required = match stage.edit_sealed::<SourceDbStageError>(|_| Ok(())) {
        Err(SourceDbStageError::InsufficientFreeSpace { required, .. }) => required,
        other => panic!("missing edit bound: {other:?}"),
    };
    assert!(required < floor + (2 << 20));
    STAGE_AVAILABLE.with(|space| space.set(Some(required + STAGE_PAGE_BYTES)));
    let entered = std::cell::Cell::new(false);
    let result = stage.edit_sealed::<SourceDbStageError>(|edit| {
        entered.set(true);
        edit.put(SourceDbStageTable::Cars, 2, &row)
    });
    assert!(entered.get() && result.is_err(), "{result:?}");
    assert_eq!(stage.sealed_content_digest().unwrap(), digest);
    assert_eq!(stage.file_bytes().unwrap(), bytes);
    STAGE_AVAILABLE.with(|space| space.set(Some(required + (2 << 20))));
    stage
        .edit_sealed::<SourceDbStageError>(|edit| edit.put(SourceDbStageTable::Cars, 2, &row))
        .unwrap();
    assert!(stage.file_bytes().unwrap() > bytes + STAGE_PAGE_BYTES);
    assert_eq!(stage.stats().unwrap().row_count, 2);
}
