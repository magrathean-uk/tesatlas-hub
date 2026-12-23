// SPDX-License-Identifier: AGPL-3.0-only

impl HubStore {
    /// Whether `admission`, which this process loaded and verified earlier, is
    /// still the physical head its vehicle may be served: the same public row,
    /// the same source binding, an active vehicle and every condition of
    /// [`Self::physical_v3_admission_served_in`]. It reads a few rows in one
    /// snapshot. The manifest and the pack files are not looked at again.
    pub(crate) fn physical_v3_head_still_served(
        &self,
        admission: &PendingPhysicalV3Admission,
    ) -> Result<bool, StoreError> {
        let vehicle_id = admission.vehicle_id;
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let same_row: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM pending_physical_v3_admissions AS head
                      JOIN vehicles AS vehicle ON vehicle.vehicle_id = head.vehicle_id
                     WHERE head.vehicle_id = ?1 AND head.snapshot_id = ?2
                       AND head.receipt_id = ?3 AND head.head_sequence = ?4
                       AND head.manifest_sha256 = ?5 AND head.serve_state = 'public_first'
                       AND vehicle.retired_at_ms IS NULL)",
                params![
                    vehicle_id.to_string(),
                    admission.snapshot_id.to_string(),
                    admission.receipt_id,
                    i64::try_from(admission.head_sequence)
                        .map_err(|_| StoreError::InvalidStoredSequence)?,
                    admission.manifest_sha256.to_string(),
                ],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        if !same_row {
            return Ok(false);
        }
        let bound = ProjectionBinding {
            installation_id: admission.installation_id,
            account_id: admission.account_id,
            vehicle_id,
            generation: admission.manifest.generation,
            selected_car_id: admission.selected_car_id,
        };
        // A binding that cannot be read is left to the full load, which names
        // the failure.
        let current = Self::physical_projection_binding_in(&transaction, vehicle_id);
        if !current.is_ok_and(|current| current == bound) {
            return Ok(false);
        }
        self.physical_v3_admission_served_in(&transaction, vehicle_id, admission.snapshot_id)
    }
}
