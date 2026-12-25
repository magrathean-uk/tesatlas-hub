// SPDX-License-Identifier: AGPL-3.0-only

// The drive or charge an import stored as the collector's own open session,
// once the source has moved on: retired when the source has finished or deleted
// it, brought up to date while it is still open there.

impl OpenSessionState {
    /// The open drive, while it is the one an import stored.
    pub(crate) fn inherited_drive(&self) -> Option<&OpenDrive> {
        let id = self.imported_open.as_ref()?.drive_source_row_id?;
        self.open_drive.as_ref().filter(|drive| drive.id == id)
    }

    /// The open charge, while it is the one an import stored. A charge with a
    /// reading the Hub has yet to decide on is no longer only the source's.
    pub(crate) fn inherited_charge(&self) -> Option<&OpenCharge> {
        let id = self.imported_open.as_ref()?.charge_source_row_id?;
        self.open_charge
            .as_ref()
            .filter(|charge| charge.id == id && self.pending_counter_reset.is_none())
    }

    /// Forget the inherited drive without closing it: the history already
    /// holds what the source made of it.
    pub(crate) fn retire_inherited_drive(&mut self) {
        self.open_drive = None;
        if let Some(refs) = self.imported_open.as_mut() {
            refs.drive_source_row_id = None;
            refs.drive_position_count = 0;
        }
        self.leave_retired_phase(VehiclePhase::Driving);
    }

    /// The same for the inherited charge.
    pub(crate) fn retire_inherited_charge(&mut self) {
        self.open_charge = None;
        if let Some(refs) = self.imported_open.as_mut() {
            refs.charge_source_row_id = None;
            refs.charge_sample_count = 0;
        }
        self.leave_retired_phase(VehiclePhase::Charging);
    }

    fn leave_retired_phase(&mut self, retired: VehiclePhase) {
        if self.phase != retired {
            return;
        }
        self.phase = if self.open_drive.is_some() {
            VehiclePhase::Driving
        } else if self.open_charge.is_some() {
            VehiclePhase::Charging
        } else if let Some(open) = self.open_state.as_ref() {
            phase_from_vehicle_state(&open.state)
        } else {
            VehiclePhase::Online
        };
    }

    /// Rebuild the inherited charge from the source's newer rows, as an import
    /// seeds it.
    pub(crate) fn refresh_inherited_charge(
        &mut self,
        process: &SourceDbChargingProcess,
        samples: &[SourceDbCharge],
    ) {
        self.open_charge = Some(open_charge_from_source(process, samples));
        if let Some(refs) = self.imported_open.as_mut() {
            refs.charge_sample_count = samples.len() as u64;
        }
        if let Some(newest) = samples.iter().map(|sample| sample.date_ms).max() {
            self.imported_charge_watermark_ms = self.imported_charge_watermark_ms.max(Some(newest));
            self.last_observed_at_ms = self.last_observed_at_ms.max(Some(newest));
        }
    }
}
