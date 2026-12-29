// SPDX-License-Identifier: AGPL-3.0-only

// How much temporary space a direct capture asks for: the limits of its state
// spool, the reserve they need, and the smaller spool of a tight refresh.

/// The optional changed-row payload can dominate a tiny update. If the
/// full allowance is unavailable, bind both enforced spool limits to what
/// fits after the fixed rows, output estimate, pack scratch and free floor.
/// An update that outgrows this budget still fails before publication.
fn admit_direct_spool(
    writer: &ProjectionPackWriter,
    state: Option<SourceDbProjectionStateLimits>,
    mode: DirectCaptureMode,
    output: u64,
    floor: u64,
) -> Result<Option<SourceDbProjectionStateLimits>, SourceDbDirectError> {
    let check = |state: Option<SourceDbProjectionStateLimits>| {
        let reserve = state
            .map(|limits| direct_state_reserve_bytes(limits, mode))
            .transpose()?
            .unwrap_or(0)
            .checked_add(floor)
            .ok_or(SourceDbDirectError::TargetCapacityOverflow)?;
        writer
            .ensure_incremental_capture_capacity_with_final_estimate(output, reserve)
            .map_err(SourceDbDirectError::from)
    };
    let Err(error) = check(state) else {
        return Ok(state);
    };
    if let Some(mut limits) = state
        && matches!(mode, DirectCaptureMode::SuccessorDiff { .. })
        && let SourceDbDirectError::Pack(
            crate::hub_pack::ProjectionPackError::InsufficientFreeSpace {
                required,
                available,
            },
        ) = &error
        && let Some(shortfall) = required.checked_sub(*available)
        && shortfall < limits.max_changed_payload_bytes
        && shortfall < limits.max_state_bytes
    {
        limits.max_state_bytes -= shortfall;
        limits.max_changed_payload_bytes -= shortfall;
        check(Some(limits))?;
        return Ok(Some(limits));
    }
    Err(error)
}

/// A spool that admission cut to the free space is short of disk, not of its
/// configured limit, when the changed rows outgrow it: name that instead.
fn name_short_direct_spool(
    error: SourceDbDirectError,
    planned: Option<SourceDbProjectionStateLimits>,
    admitted: Option<SourceDbProjectionStateLimits>,
) -> SourceDbDirectError {
    let outgrown = match &error {
        SourceDbDirectError::ProjectionState(state)
        | SourceDbDirectError::Fragment(SourceDbFragmentError::ProjectionState(state)) => state.is_spool_limit(),
        _ => false,
    };
    match (planned, admitted) {
        (Some(planned), Some(admitted)) if outgrown && admitted.max_state_bytes < planned.max_state_bytes => {
            SourceDbProjectionStateError::InsufficientFreeSpace {
                required: planned.max_state_bytes,
                available: admitted.max_state_bytes,
            }
            .into()
        }
        _ => error,
    }
}

/// Turn exact exported-snapshot row counts into the tight durable spool limit
/// used by both SQLite and pack-writer admission. This avoids reserving the
/// configured 4 GiB safety ceiling for a small source while still preventing
/// the two writers from independently consuming the same free-space floor.
fn direct_projection_state_limits(
    counts: SourceDbCounts,
    read_limits: SourceDbReadLimits,
    capture_mode: DirectCaptureMode,
) -> Result<SourceDbProjectionStateLimits, SourceDbDirectError> {
    let state_rows = counts
        .cars
        .checked_add(counts.drives)
        .and_then(|value| value.checked_add(counts.positions))
        .and_then(|value| value.checked_add(counts.charging_processes))
        .and_then(|value| value.checked_add(counts.charges))
        .and_then(|value| value.checked_add(counts.states))
        .and_then(|value| value.checked_add(counts.updates))
        .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)?;
    let bytes_per_row = match capture_mode {
        DirectCaptureMode::SuccessorDiff { .. } => DIRECT_SUCCESSOR_STATE_BYTES_PER_ROW,
        DirectCaptureMode::PublishPacks
        | DirectCaptureMode::WindowRebind
        | DirectCaptureMode::LegacyBridgeCapture => DIRECT_INITIAL_STATE_BYTES_PER_ROW,
    };
    let row_bytes = state_rows
        .checked_mul(bytes_per_row)
        .and_then(|value| value.checked_add(DIRECT_STATE_FIXED_BYTES))
        .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)?;
    let minimum_state_bytes = 64 * 1024;
    let base_state_bytes = row_bytes.max(minimum_state_bytes);
    if base_state_bytes > read_limits.maximum_stage_bytes {
        return Err(SourceDbDirectError::ProjectionStateCapacityExceeded {
            required: base_state_bytes,
            maximum: read_limits.maximum_stage_bytes,
        });
    }
    // A successor retains every row that is new or changed since the last
    // import, which can be most of the history: it may use the whole stage
    // limit, and admission cuts that to the free space. A rebind retains only
    // the source rows in or near the Hub's own windows.
    let payload_room = read_limits.maximum_stage_bytes.saturating_sub(base_state_bytes).max(1);
    let changed_payload_bytes = match capture_mode {
        DirectCaptureMode::SuccessorDiff { .. } => payload_room,
        DirectCaptureMode::WindowRebind => payload_room.min(DIRECT_REBIND_RETAINED_PAYLOAD_BYTES),
        DirectCaptureMode::PublishPacks | DirectCaptureMode::LegacyBridgeCapture => 1,
    };
    let max_state_bytes = match capture_mode {
        DirectCaptureMode::SuccessorDiff { .. } | DirectCaptureMode::WindowRebind => base_state_bytes
            .checked_add(changed_payload_bytes)
            .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)?,
        DirectCaptureMode::PublishPacks | DirectCaptureMode::LegacyBridgeCapture => {
            base_state_bytes
        }
    };
    if max_state_bytes > read_limits.maximum_stage_bytes {
        return Err(SourceDbDirectError::ProjectionStateCapacityExceeded {
            required: max_state_bytes,
            maximum: read_limits.maximum_stage_bytes,
        });
    }
    Ok(SourceDbProjectionStateLimits {
        max_rows: state_rows.max(1),
        max_state_bytes,
        max_changed_payload_bytes: changed_payload_bytes,
        minimum_free_bytes: read_limits.minimum_free_bytes,
    })
}

/// The scratch room one capture admits for its state: the spool and, for a
/// rebind, the frozen copy of its digests that the seam is compared with.
fn direct_state_reserve_bytes(
    limits: SourceDbProjectionStateLimits,
    capture_mode: DirectCaptureMode,
) -> Result<u64, SourceDbDirectError> {
    let frozen_bytes = match capture_mode {
        DirectCaptureMode::WindowRebind => limits.max_rows.checked_mul(FROZEN_PRIOR_BYTES_PER_ROW),
        _ => Some(0),
    };
    frozen_bytes
        .and_then(|bytes| bytes.checked_add(limits.max_state_bytes))
        .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)
}
