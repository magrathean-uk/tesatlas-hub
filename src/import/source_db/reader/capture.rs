// SPDX-License-Identifier: AGPL-3.0-only

fn discard_stage_after_error(
    stage: SourceDbStage,
    primary: SourceDbReaderError,
) -> SourceDbReaderError {
    match stage.discard() {
        Ok(()) => primary,
        Err(error) => SourceDbReaderError::StageCleanupFailure {
            primary: Box::new(primary),
            cleanup: SourceDbStageCleanupFailureKind::from(&error),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDbStageCleanupFailureKind {
    MissingOrChanged,
    UnsafePath,
    RemoveFailed,
    Other,
}

impl From<&SourceDbStageError> for SourceDbStageCleanupFailureKind {
    fn from(error: &SourceDbStageError) -> Self {
        match error {
            SourceDbStageError::InspectPath { .. }
            | SourceDbStageError::StagePathIdentityChanged(_)
            | SourceDbStageError::DirectoryIdentityChanged(_) => Self::MissingOrChanged,
            SourceDbStageError::UnexpectedLinkCount { actual: 0, .. } => Self::MissingOrChanged,
            SourceDbStageError::SymlinkPath(_)
            | SourceDbStageError::ExpectedDirectory(_)
            | SourceDbStageError::ExpectedFile(_)
            | SourceDbStageError::UnexpectedLinkCount { .. }
            | SourceDbStageError::UnexpectedOwner { .. }
            | SourceDbStageError::InsecurePermissions { .. }
            | SourceDbStageError::InvalidStagePath => Self::UnsafePath,
            SourceDbStageError::RemoveStage { .. } => Self::RemoveFailed,
            _ => Self::Other,
        }
    }
}

impl std::fmt::Display for SourceDbStageCleanupFailureKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::MissingOrChanged => "missing-or-changed",
            Self::UnsafePath => "unsafe-path",
            Self::RemoveFailed => "remove-failed",
            Self::Other => "other",
        })
    }
}
