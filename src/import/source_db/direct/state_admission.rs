// SPDX-License-Identifier: AGPL-3.0-only

// How much temporary space a direct capture asks for: the limits of its state
// spool, the reserve they need, and the smaller spool of a tight refresh.

/// The optional changed-row payload can dominate a tiny update. If the
/// full allowance is unavailable, bind both enforced spool limits to what
/// fits after the fixed rows, output estimate, pack scratch and free floor.
/// The payload never gets less than it would without any page overhead up
/// to the 256 MiB every successor is offered, so the larger file ceiling
/// refuses no update that a ceiling without overhead would admit.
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
        && let Some(file_bytes) = limits.max_state_bytes.checked_sub(shortfall)
        && let Some(room) = direct_state_row_bytes(limits.max_rows, mode)
            .and_then(|rows| file_bytes.checked_sub(rows))
        && room > 0
    {
        limits.max_state_bytes = file_bytes;
        limits.max_changed_payload_bytes =
            successor_payload_bytes(room, limits.max_changed_payload_bytes);
        check(Some(limits))?;
        return Ok(Some(limits));
    }
    Err(error)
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
    let base_state_bytes = direct_state_row_bytes(state_rows, capture_mode)
        .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)?;
    if base_state_bytes > read_limits.maximum_stage_bytes {
        return Err(SourceDbDirectError::ProjectionStateCapacityExceeded {
            required: base_state_bytes,
            maximum: read_limits.maximum_stage_bytes,
        });
    }
    // A rebind retains the source rows in or near the Hub's own windows, so
    // it has a fixed room for payloads. A successor retains every new or
    // changed row, so its room grows with the source, and its file also holds
    // the pages those payloads leave part empty.
    let room = read_limits.maximum_stage_bytes.saturating_sub(base_state_bytes);
    let (changed_payload_bytes, payload_file_bytes) = match capture_mode {
        DirectCaptureMode::SuccessorDiff { .. } => {
            let wanted = state_rows
                .saturating_mul(DIRECT_SUCCESSOR_CHANGED_BYTES_PER_ROW)
                .max(DIRECT_SUCCESSOR_CHANGED_PAYLOAD_BYTES);
            let payload = successor_payload_bytes(room, wanted).max(1);
            let file = payload
                .saturating_mul(DIRECT_SUCCESSOR_PAGE_FACTOR)
                .min(room)
                .max(payload);
            (payload, file)
        }
        DirectCaptureMode::WindowRebind => {
            let payload = room.clamp(1, DIRECT_SUCCESSOR_CHANGED_PAYLOAD_BYTES);
            (payload, payload)
        }
        DirectCaptureMode::PublishPacks | DirectCaptureMode::LegacyBridgeCapture => (1, 0),
    };
    let max_state_bytes = base_state_bytes
        .checked_add(payload_file_bytes)
        .ok_or(SourceDbDirectError::ProjectionStateCapacityOverflow)?;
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

/// The spool bytes of the rows themselves, without changed payloads.
fn direct_state_row_bytes(state_rows: u64, capture_mode: DirectCaptureMode) -> Option<u64> {
    let bytes_per_row = match capture_mode {
        DirectCaptureMode::SuccessorDiff { .. } => DIRECT_SUCCESSOR_STATE_BYTES_PER_ROW,
        DirectCaptureMode::PublishPacks
        | DirectCaptureMode::WindowRebind
        | DirectCaptureMode::LegacyBridgeCapture => DIRECT_INITIAL_STATE_BYTES_PER_ROW,
    };
    state_rows
        .checked_mul(bytes_per_row)
        .and_then(|value| value.checked_add(DIRECT_STATE_FIXED_BYTES))
        .map(|value| value.max(64 * 1024))
}

/// A successor's payload allowance inside `room` file bytes: what it wants,
/// leaving room for page overhead. A tight room still offers as much of the
/// first 256 MiB as fits, and then the file limit is the one that can trip.
fn successor_payload_bytes(room: u64, wanted: u64) -> u64 {
    wanted
        .min(room / DIRECT_SUCCESSOR_PAGE_FACTOR)
        .max(room.min(DIRECT_SUCCESSOR_CHANGED_PAYLOAD_BYTES))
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
