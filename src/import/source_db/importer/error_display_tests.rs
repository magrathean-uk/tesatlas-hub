// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use crate::runtime::name_test_support::{ErrorExample, assert_name_free, example};

impl ErrorExample for SourceDbImportError {
    fn error_example() -> Self {
        SourceDbImportError::InvalidSelectedCarId
    }
}

#[test]
fn every_reachable_error_display_omits_the_source_project_name() {
    fn check_source_db_import_error(error: SourceDbImportError) {
        match &error {
            SourceDbImportError::HistoryRefreshInterrupted => (),
            SourceDbImportError::HistoryRefreshTimedOut => (),
            SourceDbImportError::PhysicalPublication(..) => (),
            SourceDbImportError::PhysicalHeadWithheld { .. } => (),
            SourceDbImportError::InvalidSelectedCarId => (),
            SourceDbImportError::InvalidImportGeneration { .. } => (),
            SourceDbImportError::SelectedCarMissing => (),
            SourceDbImportError::ProjectionStateCaptureMissing => (),
            SourceDbImportError::LegacyDirectImportRebaseRequired => (),
            SourceDbImportError::DirectDeltaBatchOverflow => (),
            SourceDbImportError::DirectDeltaBatchLimitExceeded { .. } => (),
            SourceDbImportError::DirectDeltaRowTooLarge { .. } => (),
            SourceDbImportError::DecodeDirectDeltaRow(..) => (),
            SourceDbImportError::SerializeDirectDeltaRow(..) => (),
            SourceDbImportError::InvalidDirectDeltaRow => (),
            SourceDbImportError::InvalidDirectDeltaTombstone => (),
            SourceDbImportError::SourceFingerprintTooLarge => (),
            SourceDbImportError::SourceFingerprint(..) => (),
            SourceDbImportError::StableVehicleIdentityMissing => (),
            SourceDbImportError::SourceVehicleIdentityChangedDuringCapture => (),
            SourceDbImportError::CutoverCarMismatch => (),
            SourceDbImportError::CutoverUnsettled => (),
            SourceDbImportError::Schema22PostCommit { .. } => (),
            SourceDbImportError::Schema22Preparation(..) => (),
            SourceDbImportError::PublicationCapture { .. } => (),
            SourceDbImportError::PublicationAdoption { .. } => (),
            SourceDbImportError::HistoryPublicationPreparation { .. } => (),
            SourceDbImportError::Reader(..) => (),
            SourceDbImportError::Direct(..) => (),
            SourceDbImportError::Stage(..) => (),
            SourceDbImportError::Projection(..) => (),
            SourceDbImportError::Store(..) => (),
            SourceDbImportError::Pack(..) => (),
            SourceDbImportError::Fragments(..) => (),
            SourceDbImportError::ProjectionState(..) => (),
            SourceDbImportError::SeamPublication(..) => (),
            SourceDbImportError::ImportBaseReplacementRefused { .. } => (),
        }
        assert_name_free(&error);
    }
    check_source_db_import_error(SourceDbImportError::HistoryRefreshInterrupted);
    check_source_db_import_error(SourceDbImportError::HistoryRefreshTimedOut);
    check_source_db_import_error(SourceDbImportError::PhysicalPublication(example()));
    check_source_db_import_error(SourceDbImportError::PhysicalHeadWithheld {
        vehicle_id: example(),
        legacy_snapshot_id: example(),
    });
    check_source_db_import_error(SourceDbImportError::InvalidSelectedCarId);
    check_source_db_import_error(SourceDbImportError::InvalidImportGeneration {
        table: "drives",
        id: crate::db::hub_ids::HUB_ID_BASE,
    });
    check_source_db_import_error(SourceDbImportError::SelectedCarMissing);
    check_source_db_import_error(SourceDbImportError::ProjectionStateCaptureMissing);
    check_source_db_import_error(SourceDbImportError::LegacyDirectImportRebaseRequired);
    check_source_db_import_error(SourceDbImportError::DirectDeltaBatchOverflow);
    check_source_db_import_error(SourceDbImportError::DirectDeltaBatchLimitExceeded {
        maximum: example(),
    });
    check_source_db_import_error(SourceDbImportError::DirectDeltaRowTooLarge {
        payload_bytes: example(),
    });
    check_source_db_import_error(SourceDbImportError::DecodeDirectDeltaRow(example()));
    check_source_db_import_error(SourceDbImportError::SerializeDirectDeltaRow(example()));
    check_source_db_import_error(SourceDbImportError::InvalidDirectDeltaRow);
    check_source_db_import_error(SourceDbImportError::InvalidDirectDeltaTombstone);
    check_source_db_import_error(SourceDbImportError::SourceFingerprintTooLarge);
    check_source_db_import_error(SourceDbImportError::SourceFingerprint(example()));
    check_source_db_import_error(SourceDbImportError::StableVehicleIdentityMissing);
    check_source_db_import_error(
        SourceDbImportError::SourceVehicleIdentityChangedDuringCapture,
    );
    check_source_db_import_error(SourceDbImportError::CutoverCarMismatch);
    check_source_db_import_error(SourceDbImportError::CutoverUnsettled);
    check_source_db_import_error(SourceDbImportError::Schema22PostCommit {
        vehicle_id: example(),
        legacy_snapshot_id: example(),
        source: example(),
    });
    check_source_db_import_error(SourceDbImportError::Schema22Preparation(example()));
    check_source_db_import_error(SourceDbImportError::PublicationCapture {
        vehicle_id: example(),
        reason: "the capture directory is full".to_owned(),
    });
    check_source_db_import_error(SourceDbImportError::PublicationAdoption {
        vehicle_id: example(),
        reason: "the capture file is missing".to_owned(),
    });
    check_source_db_import_error(SourceDbImportError::HistoryPublicationPreparation {
        vehicle_id: example(),
        reason: "the capture could not be prepared".to_owned(),
    });
    check_source_db_import_error(SourceDbImportError::Reader(example()));
    check_source_db_import_error(SourceDbImportError::Direct(example()));
    check_source_db_import_error(SourceDbImportError::Stage(example()));
    check_source_db_import_error(SourceDbImportError::Projection(example()));
    check_source_db_import_error(SourceDbImportError::Store(example()));
    check_source_db_import_error(SourceDbImportError::Pack(example()));
    check_source_db_import_error(SourceDbImportError::Fragments(example()));
    check_source_db_import_error(SourceDbImportError::ProjectionState(example()));
    check_source_db_import_error(SourceDbImportError::SeamPublication(
        "the publication gate is held".to_owned(),
    ));
    check_source_db_import_error(SourceDbImportError::ImportBaseReplacementRefused {
        used: example(),
        limit: example(),
    });
}
