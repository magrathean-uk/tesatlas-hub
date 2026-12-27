// SPDX-License-Identifier: AGPL-3.0-only

const HUB_SYNC_V1_1_3_PROFILE: &str = "hub-sync-v1@1.3.0";
const PHYSICAL_V3_RECEIPT_PREFIX: &str = "pv3_";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PhysicalV3AdmissionVisibility {
    Any,
    PublicMarker,
    Served,
}

/// A vehicle's current physical head in the catalogue, and the first of its
/// packs whose file is missing or does not hold the named bytes.
struct StoredPhysicalV3Head {
    admission: PendingPhysicalV3Admission,
    /// Whether the asked visibility lets a client see it.
    visible: bool,
    damaged_pack: Option<Sha256Digest>,
}

/// What a new physical head is published over.
pub(crate) struct PhysicalV3PublicationBase {
    pub(crate) state: PhysicalV3PublicationState,
    /// Whether every pack of the current head is in place and verifies. When
    /// it is not, the new head replaces the current one without a changed set.
    pub(crate) intact: bool,
}

/// The refusal of a head with a missing or damaged pack. The log names the
/// pack and the remedy, which the error, shared with a catalogue that
/// contradicts itself, cannot.
fn physical_v3_head_pack_damaged(pack: Sha256Digest) -> StoreError {
    tracing::warn!(%pack, "a pack file of the current physical head is missing or damaged; an import or a hand-back publishes the head again");
    StoreError::PhysicalV3AdmissionConflict
}

/// The verified replacement and its predecessor. Writing it does not commit the
/// caller's transaction, so the same admission can accompany a history commit.
struct PreparedPhysicalV3Rotation {
    prior: PendingPhysicalV3Admission,
    /// Whether the prior head stays for a rebase. One with a missing or
    /// damaged pack does not: it cannot be served in full, and its rows would
    /// make every backup fail until they expire.
    retain_prior: bool,
    next: PendingPhysicalV3Admission,
    retained_at_ms: i64,
    expires_at_ms: i64,
}

/// An installed, verified physical head whose catalogue write belongs to an
/// import transaction. The old head remains readable until that commit.
pub(crate) struct PreparedHistoryPhysicalHead {
    publication: crate::physical_publication::PhysicalV3Publication,
    rotation: Option<PreparedPhysicalV3Rotation>,
    delta: Option<Box<crate::sync::physical_delta_pack::StagedPhysicalDelta>>,
}

impl PreparedHistoryPhysicalHead {
    pub(crate) fn unchanged(admission: PendingPhysicalV3Admission) -> Self {
        Self {
            publication: crate::physical_publication::PhysicalV3Publication {
                kind: crate::physical_publication::PhysicalV3PublicationKind::Unchanged,
                admission,
            },
            rotation: None,
            delta: None,
        }
    }

    pub(crate) fn publication(&self) -> &crate::physical_publication::PhysicalV3Publication {
        &self.publication
    }

    fn write(&self, transaction: &Transaction<'_>, packs_dir: &Path) -> Result<(), StoreError> {
        use crate::physical_publication::PhysicalV3PublicationKind;
        let head = &self.publication.admission;
        match self.publication.kind {
            PhysicalV3PublicationKind::FirstHead => publish_first_physical_v3_admission_in(transaction, head),
            PhysicalV3PublicationKind::Rotation => self.rotation.as_ref()
                .ok_or(StoreError::PhysicalV3AdmissionConflict)?
                .write(transaction, self.delta.as_deref(), packs_dir, "public_first"),
            PhysicalV3PublicationKind::Unchanged => {
                let matched = transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM pending_physical_v3_admissions
                      WHERE vehicle_id = ?1 AND snapshot_id = ?2 AND receipt_id = ?3
                        AND serve_state = 'public_first')",
                    params![head.vehicle_id.to_string(), head.snapshot_id.to_string(), head.receipt_id],
                    |row| row.get::<_, bool>(0),
                ).map_err(StoreError::Query)?;
                if matched { Ok(()) } else { Err(StoreError::PhysicalV3AdmissionConflict) }
            }
            PhysicalV3PublicationKind::ResumedRotation => Err(StoreError::PhysicalV3AdmissionConflict),
        }
    }
}

fn physical_v3_expiry(retained_at_ms: i64) -> Result<i64, StoreError> {
    retained_at_ms
        .checked_add(RETIRED_LINEAGE_PACK_RETENTION_MS)
        .filter(|expires| retained_at_ms >= 0 && *expires > retained_at_ms && *expires <= 9_007_199_254_740_991)
        .ok_or(StoreError::PhysicalV3RetentionInvalid)
}

impl PreparedPhysicalV3Rotation {
    fn new(
        prior: PendingPhysicalV3Admission,
        retain_prior: bool,
        next: PendingPhysicalV3Admission,
        retained_at_ms: i64,
        expires_at_ms: i64,
    ) -> Result<Self, StoreError> {
        if next.installation_id != prior.installation_id
            || next.account_id != prior.account_id
            || next.vehicle_id != prior.vehicle_id
            || next.selected_car_id != prior.selected_car_id
            || next.manifest.generation != prior.manifest.generation
            || next.head_sequence <= prior.head_sequence
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        Ok(Self { prior, retain_prior, next, retained_at_ms, expires_at_ms })
    }

    fn write(
        &self,
        transaction: &Transaction<'_>,
        delta: Option<&crate::sync::physical_delta_pack::StagedPhysicalDelta>,
        packs_dir: &Path,
        serve_state: &'static str,
    ) -> Result<(), StoreError> {
        let vehicle_key = self.next.vehicle_id.to_string();
        let stored_snapshot: Option<String> = transaction
            .query_row(
                "SELECT snapshot_id FROM pending_physical_v3_admissions
                  WHERE vehicle_id = ?1 AND serve_state = 'public_first'",
                [&vehicle_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        if stored_snapshot.as_deref() != Some(self.prior.snapshot_id.to_string().as_str()) {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        if self.retain_prior {
            insert_retained_physical_v3_admission(
                transaction,
                &self.prior,
                self.retained_at_ms,
                self.expires_at_ms,
            )?;
        }
        transaction
            .execute(
                "DELETE FROM pending_physical_v3_admissions WHERE vehicle_id = ?1",
                [&vehicle_key],
            )
            .map_err(StoreError::PublishManifest)?;
        insert_pending_physical_v3_admission(transaction, &self.next, serve_state)?;
        // A changed set applies to a retained prior head only.
        if let Some(delta) = delta.filter(|_| self.retain_prior) {
            insert_physical_v3_delta_transition(transaction, &self.prior, &self.next, delta, packs_dir)?;
        }
        Ok(())
    }
}

fn publish_first_physical_v3_admission_in(
    transaction: &Transaction<'_>,
    admission: &PendingPhysicalV3Admission,
) -> Result<(), StoreError> {
    let existing: Option<String> = transaction
        .query_row(
            "SELECT snapshot_id FROM pending_physical_v3_admissions WHERE vehicle_id = ?1",
            [admission.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)?;
    if existing.is_some() {
        return Err(StoreError::PhysicalV3SecondHeadUnsupported(admission.vehicle_id));
    }
    insert_pending_physical_v3_admission(transaction, admission, "public_first")
}

impl HubStore {
    pub(crate) fn prepare_history_physical_head(
        &self,
        _gate: &PublicationGate,
        candidate: &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        delta: Option<Box<crate::sync::physical_delta_pack::StagedPhysicalDelta>>,
        prior_sequence: Option<u64>,
        now_ms: i64,
    ) -> Result<PreparedHistoryPhysicalHead, StoreError> {
        use crate::physical_publication::{PhysicalV3Publication, PhysicalV3PublicationKind as Kind};
        let admission = self.validate_physical_v3_candidate(candidate)?;
        let rotation = if let Some(sequence) = prior_sequence {
            let prior = self
                .stored_physical_v3_head(admission.vehicle_id, false, PhysicalV3AdmissionVisibility::PublicMarker)?
                .filter(|prior| prior.admission.head_sequence == sequence)
                .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
            let retain_prior = prior.damaged_pack.is_none() && !candidate.replaces_damaged_head();
            Some(PreparedPhysicalV3Rotation::new(
                prior.admission, retain_prior, admission.clone(), now_ms, physical_v3_expiry(now_ms)?,
            )?)
        } else {
            None
        };
        let kind = if rotation.is_some() { Kind::Rotation } else { Kind::FirstHead };
        Ok(PreparedHistoryPhysicalHead { publication: PhysicalV3Publication { kind, admission }, rotation, delta })
    }

    /// Admit one fixture-built physical snapshot through the same private,
    /// durable production path used by a future source capture. This surface
    /// is absent from default product builds and exists only for the explicit
    /// interop example feature.
    #[cfg(feature = "interop-fixture")]
    #[doc(hidden)]
    pub fn stage_interop_physical_v3_admission(
        &self,
        candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let publication_gate = self.try_acquire_publication_gate()?;
        self.stage_pending_physical_v3_admission(&publication_gate, candidate)
    }

    /// Rotate and explicitly activate one fixture-built successor through the
    /// production storage path. The blocked-state check prevents this feature
    /// only helper from hiding an accidental public successor before the
    /// retained checkpoint has been supplied to activation.
    #[cfg(feature = "interop-fixture")]
    #[doc(hidden)]
    pub fn rotate_and_activate_interop_physical_v3_admission_at(
        &self,
        candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        retained_receipt_id: &str,
        retained_at_ms: i64,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let publication_gate = self.try_acquire_publication_gate()?;
        let rotated = self.rotate_pending_physical_v3_admission_at(
            &publication_gate,
            candidate,
            retained_at_ms,
        )?;
        match self.unserved_physical_v3_control_admission_for_vehicle(rotated.vehicle_id) {
            Err(StoreError::PhysicalV3SecondHeadUnsupported(vehicle_id))
                if vehicle_id == rotated.vehicle_id => {}
            _ => return Err(StoreError::PhysicalV3AdmissionConflict),
        }
        let active = self.activate_pending_physical_v3_rotation_at(
            &publication_gate,
            rotated.vehicle_id,
            retained_receipt_id,
            retained_at_ms,
        )?;
        if self
            .unserved_physical_v3_control_admission_for_vehicle(active.vehicle_id)?
            .as_ref()
            != Some(&active)
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        Ok(active)
    }

    /// Stage one complete physical schema-2.2 snapshot behind a private,
    /// durable marker. The generic current-manifest and pack-serving catalogue
    /// remains untouched. The caller must hold this store's publication gate
    /// across both candidate creation and this call.
    pub(crate) fn stage_pending_physical_v3_admission(
        &self,
        publication_gate: &PublicationGate,
        mut candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let result = self.stage_pending_physical_v3_admission_inner(&candidate);
        candidate.retain_catalogued_objects();
        match result {
            Ok(admission) => Ok(admission),
            Err(error) => {
                let mut cleanup_error = None;
                for chunk in &candidate.chunks {
                    if chunk.ownership()
                        == crate::hub_pack::ProjectionPackOwnership::Created
                        && let Err(source) = self.remove_unretained_pack(
                            publication_gate,
                            chunk.metadata.sha256,
                            &chunk.path,
                        ) && cleanup_error.is_none()
                        {
                            cleanup_error = Some(source);
                        }
                }
                Err(cleanup_error.unwrap_or(error))
            }
        }
    }

    fn stage_pending_physical_v3_admission_inner(
        &self,
        candidate: &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let admission = self.validate_physical_v3_candidate(candidate)?;
        if let Some(existing) =
            self.pending_physical_v3_admission_for_vehicle(admission.vehicle_id)?
        {
            return if existing == admission {
                Ok(existing)
            } else {
                Err(StoreError::PhysicalV3SecondHeadUnsupported(
                    admission.vehicle_id,
                ))
            };
        }

        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        publish_first_physical_v3_admission_in(&transaction, &admission)?;
        self.commit_physical_v3_admission(transaction, &admission)?;
        Ok(admission)
    }

    /// Fixture/recovery support for the historical two-commit rotation. Normal
    /// production uses the atomic public replacement method below.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn rotate_pending_physical_v3_admission_at(
        &self,
        publication_gate: &PublicationGate,
        candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        retained_at_ms: i64,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        self.rotate_pending_physical_v3_admission_with_delta_at(
            publication_gate, candidate, None, retained_at_ms,
        )
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn rotate_pending_physical_v3_admission_with_delta_at(
        &self,
        publication_gate: &PublicationGate,
        candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        delta: Option<crate::sync::physical_delta_pack::StagedPhysicalDelta>,
        retained_at_ms: i64,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        self.rotate_physical_v3_admission_at(publication_gate, candidate, delta, retained_at_ms, false)
    }

    /// Production has retained-prior rebase support, so replacement and public
    /// activation commit together. A crash cannot persist an unservable head
    /// whose activation later depends on the predecessor's retention deadline.
    pub(crate) fn rotate_and_activate_physical_v3_admission_with_delta_at(
        &self,
        publication_gate: &PublicationGate,
        candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        delta: Option<crate::sync::physical_delta_pack::StagedPhysicalDelta>,
        retained_at_ms: i64,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        self.rotate_physical_v3_admission_at(publication_gate, candidate, delta, retained_at_ms, true)
    }

    fn rotate_physical_v3_admission_at(
        &self,
        publication_gate: &PublicationGate,
        mut candidate: crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        mut delta: Option<crate::sync::physical_delta_pack::StagedPhysicalDelta>,
        retained_at_ms: i64,
        public: bool,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let serve_state = if public { "public_first" } else { "blocked_rotation" };
        let result = self.rotate_pending_physical_v3_admission_inner(
            publication_gate, &candidate, delta.as_ref(), retained_at_ms, serve_state,
        );
        // A failed commit acknowledgement can still leave both objects
        // catalogued. Give both candidates the same reference-aware cleanup.
        candidate.retain_catalogued_objects();
        if let Some(delta) = delta.as_mut() {
            delta.retain_catalogued_objects();
        }
        match result {
            Ok(admission) => Ok(admission),
            Err(error) => {
                let written_chunks = candidate
                    .chunks
                    .iter()
                    .filter(|chunk| chunk.may_remove_unpublished_file())
                    .map(|chunk| (chunk.metadata.sha256, chunk.path.as_path()));
                let written_deltas = delta
                    .iter()
                    .flat_map(|delta| &delta.packs)
                    .filter(|pack| pack.created)
                    .map(|pack| (pack.sha256, pack.path.as_path()));
                let mut cleanup_error = None;
                for (digest, path) in written_chunks.chain(written_deltas) {
                    if let Err(source) = self.remove_unretained_pack(publication_gate, digest, path)
                        && cleanup_error.is_none()
                    {
                        cleanup_error = Some(source);
                    }
                }
                Err(cleanup_error.unwrap_or(error))
            }
        }
    }

    fn rotate_pending_physical_v3_admission_inner(
        &self,
        gate: &PublicationGate,
        candidate: &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
        delta: Option<&crate::sync::physical_delta_pack::StagedPhysicalDelta>,
        retained_at_ms: i64,
        serve_state: &'static str,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let expires_at_ms = physical_v3_expiry(retained_at_ms)?;
        let next = self.validate_physical_v3_candidate(candidate)?;
        // The split handback verified the exact prior receipt in BUILD and
        // matched that receipt under this gate. Other writers still hash the
        // prior packs here, unless one is known to be damaged. The successor
        // is complete without them: they only decide whether the prior head
        // is worth retaining.
        let prior = self
            .stored_physical_v3_head(
                next.vehicle_id,
                !candidate.handback_packs_verified() && !candidate.replaces_damaged_head(),
                PhysicalV3AdmissionVisibility::Any,
            )?
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let retain_prior = prior.damaged_pack.is_none() && !candidate.replaces_damaged_head();
        let prior = prior.admission;
        if next == prior {
            if serve_state == "public_first"
                && self.unserved_physical_v3_control_admission_for_vehicle(next.vehicle_id)?.as_ref() != Some(&prior)
            {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            return Ok(prior);
        }
        let rotation = PreparedPhysicalV3Rotation::new(prior, retain_prior, next, retained_at_ms, expires_at_ms)?;

        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // Deleting the prior target cascades to its incoming delta. The
        // prior head itself remains retained, independently of these files.
        let displaced = if serve_state == "public_first" {
            displaced_delivery_packs(
                transaction
                    .prepare(
                        "SELECT sha256, compressed_bytes FROM physical_v3_delta_packs
                          WHERE target_receipt_id = ?1 ORDER BY ordinal",
                    )
                    .map_err(StoreError::Query)?
                    .query([&rotation.prior.receipt_id])
                    .map_err(StoreError::Query)?,
                &HashSet::new(),
            )?
        } else {
            Vec::new()
        };
        rotation.write(&transaction, delta, &self.packs_dir, serve_state)?;
        self.commit_physical_v3_rotation(transaction, &rotation, serve_state)?;
        self.reclaim_displaced_delivery_packs(gate, displaced);
        if serve_state == "public_first"
            && let Err(error) = self.reclaim_expired_physical_deliveries(
                gate, &connection, &rotation.next, retained_at_ms,
            )
        {
            tracing::warn!(%error, "expired physical delivery cleanup deferred");
        }
        Ok(rotation.next)
    }

    fn validate_physical_v3_candidate(
        &self,
        candidate: &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        if self.physical_projection_binding(candidate.binding.vehicle_id)? != candidate.binding {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        self.verify_physical_v3_candidate(candidate)
    }

    fn verify_physical_v3_candidate(
        &self,
        candidate: &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let manifest = &candidate.manifest;
        if manifest.schema != HUB_PROJECTION_SCHEMA_V3
            || manifest.mode != crate::protocol::TransferMode::FullSnapshot
            || manifest.chunks.is_empty()
            || manifest.chunks.len() != candidate.chunks.len()
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        if self.installation_id()? != candidate.binding.installation_id
            || !self.vehicle_is_active(candidate.binding.vehicle_id)?
            || manifest.installation_id != candidate.binding.installation_id
            || manifest.account_id != candidate.binding.account_id
            || manifest.vehicle_id != candidate.binding.vehicle_id
            || manifest.generation != candidate.binding.generation
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        validate_pending_physical_v3_manifest(manifest)?;
        for (expected, built) in manifest.chunks.iter().zip(&candidate.chunks) {
            let expected_path = self
                .packs_dir
                .join("sha256")
                .join(format!("{}.sqlite.zst", expected.sha256));
            if &built.metadata != expected || built.path != expected_path {
                return Err(StoreError::PhysicalV3AdmissionInvalid);
            }
            // One full verification per pack (M03-T03): the purpose check opens
            // the immutable bytes, verifies them against the schema-2.2 receiver
            // profile and only then proves the physical-publication identity, so
            // a separate profile verification here would decompress and hash
            // every pack a second time for the same answer.
            #[cfg(test)]
            StoreInstrumentation::bump(&self.instrumentation.physical_v3_pack_verifications);
            if candidate.handback_packs_verified() {
                crate::sync::physical_delta_pack::verified_immutable_pack(
                    &expected_path, expected.compressed_bytes, expected.sha256,
                    ProtocolLimits::hub_sync_v1_1_3_schema_2_2().max_compressed_pack_bytes,
                ).map_err(|source| StoreError::InspectCatalogPack { path: expected_path, source })?;
            } else {
                built.verify_hub_sync_v1_1_3_physical_purpose(manifest, &candidate.binding)
                    .map_err(StoreError::PhysicalV3Pack)?;
            }
        }
        physical_v3_admission_from_manifest(manifest, candidate.binding.selected_car_id)
    }

    fn commit_physical_v3_admission(
        &self,
        transaction: Transaction<'_>,
        admission: &PendingPhysicalV3Admission,
    ) -> Result<(), StoreError> {
        if let Err(source) = crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueBeforeCommit,
        ) {
            drop(transaction);
            return match self.physical_v3_admission_commit_state(admission)? {
                ManifestCommitState::Absent => Err(StoreError::CatalogueDurability(source)),
                ManifestCommitState::Exact | ManifestCommitState::Conflicting => {
                    Err(StoreError::PhysicalV3AdmissionConflict)
                }
            };
        }
        if transaction.commit().is_err() {
            return match self.physical_v3_admission_commit_state(admission)? {
                ManifestCommitState::Exact => Ok(()),
                ManifestCommitState::Absent => Err(StoreError::PhysicalV3AdmissionConflict),
                ManifestCommitState::Conflicting => Err(StoreError::PhysicalV3AdmissionConflict),
            };
        }
        if crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueAfterCommit,
        )
        .is_err()
        {
            return match self.physical_v3_admission_commit_state(admission)? {
                ManifestCommitState::Exact => Ok(()),
                ManifestCommitState::Absent | ManifestCommitState::Conflicting => {
                    Err(StoreError::PhysicalV3AdmissionConflict)
                }
            };
        }
        Ok(())
    }

    fn physical_v3_admission_commit_state(
        &self,
        expected: &PendingPhysicalV3Admission,
    ) -> Result<ManifestCommitState, StoreError> {
        match self.pending_physical_v3_admission_for_vehicle(expected.vehicle_id) {
            Ok(Some(stored)) if stored == *expected => Ok(ManifestCommitState::Exact),
            Ok(None) => Ok(ManifestCommitState::Absent),
            Ok(Some(_)) | Err(StoreError::PhysicalV3AdmissionConflict) => {
                Ok(ManifestCommitState::Conflicting)
            }
            Err(error) => Err(error),
        }
    }

    fn commit_physical_v3_rotation(
        &self,
        transaction: Transaction<'_>,
        rotation: &PreparedPhysicalV3Rotation,
        serve_state: &str,
    ) -> Result<(), StoreError> {
        if let Err(source) = crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueBeforeCommit,
        ) {
            drop(transaction);
            return match self.physical_v3_rotation_commit_state(rotation, serve_state)? {
                ManifestCommitState::Absent => Err(StoreError::CatalogueDurability(source)),
                ManifestCommitState::Exact | ManifestCommitState::Conflicting => {
                    Err(StoreError::PhysicalV3AdmissionConflict)
                }
            };
        }
        if transaction.commit().is_err() {
            return match self.physical_v3_rotation_commit_state(rotation, serve_state)? {
                ManifestCommitState::Exact => Ok(()),
                ManifestCommitState::Absent | ManifestCommitState::Conflicting => {
                    Err(StoreError::PhysicalV3AdmissionConflict)
                }
            };
        }
        if crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueAfterCommit,
        )
        .is_err()
        {
            return match self.physical_v3_rotation_commit_state(rotation, serve_state)? {
                ManifestCommitState::Exact => Ok(()),
                ManifestCommitState::Absent | ManifestCommitState::Conflicting => {
                    Err(StoreError::PhysicalV3AdmissionConflict)
                }
            };
        }
        Ok(())
    }

    fn physical_v3_rotation_commit_state(
        &self,
        rotation: &PreparedPhysicalV3Rotation,
        serve_state: &str,
    ) -> Result<ManifestCommitState, StoreError> {
        let PreparedPhysicalV3Rotation { prior, retain_prior, next, retained_at_ms, expires_at_ms } = rotation;
        let current = self.pending_physical_v3_admission_for_vehicle(next.vehicle_id);
        let actual_serve_state: Option<String> = self.open_read_only_connection()?.query_row(
            "SELECT serve_state FROM pending_physical_v3_admissions WHERE vehicle_id = ?1",
            [next.vehicle_id.to_string()], |row| row.get(0),
        ).optional().map_err(StoreError::Query)?;
        let retained = self.retained_physical_v3_admission_for_receipt_at(
            next.vehicle_id,
            &prior.receipt_id,
            *retained_at_ms,
            true,
        );
        match (current, retained) {
            (Ok(Some(current)), Ok(Some(retained)))
                if *retain_prior
                    && current == *next
                    && actual_serve_state.as_deref() == Some(serve_state)
                    && retained.admission == *prior
                    && retained.retained_at_ms == *retained_at_ms
                    && retained.expires_at_ms == *expires_at_ms =>
            {
                Ok(ManifestCommitState::Exact)
            }
            (Ok(Some(current)), Ok(None))
                if !*retain_prior
                    && current == *next
                    && actual_serve_state.as_deref() == Some(serve_state) =>
            {
                Ok(ManifestCommitState::Exact)
            }
            (Ok(Some(current)), Ok(None)) if current == *prior => Ok(ManifestCommitState::Absent),
            (Err(error), _) | (_, Err(error)) => Err(error),
            _ => Ok(ManifestCommitState::Conflicting),
        }
    }

    /// Promote one already-rotated, verified PhysicalV3 successor while holding
    /// the same publication gate used for rotation. Recovery uses its persisted
    /// identity independently of any newer source snapshot.
    pub(crate) fn activate_pending_physical_v3_rotation_at(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        retained_receipt_id: &str,
        now_ms: i64,
    ) -> Result<PendingPhysicalV3Admission, StoreError> {
        let current = self
            .pending_physical_v3_admission_for_vehicle(vehicle_id)?
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let retained = self
            .retained_physical_v3_admission_for_receipt_at(
                vehicle_id,
                retained_receipt_id,
                now_ms,
                true,
            )?
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let prior = &retained.admission;
        if self.immediate_retained_physical_v3_receipt(vehicle_id, current.head_sequence)?
            .as_deref()
            != Some(retained_receipt_id)
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        if current.installation_id != prior.installation_id
            || current.account_id != prior.account_id
            || current.vehicle_id != prior.vehicle_id
            || current.selected_car_id != prior.selected_car_id
            || current.manifest.generation != prior.manifest.generation
            || current.head_sequence <= prior.head_sequence
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let state: Option<String> = transaction
            .query_row(
                "SELECT serve_state FROM pending_physical_v3_admissions
                  WHERE vehicle_id = ?1 AND snapshot_id = ?2",
                params![vehicle_id.to_string(), current.snapshot_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        match state.as_deref() {
            Some("public_first") => return Ok(current),
            Some("blocked_rotation") => {}
            _ => return Err(StoreError::PhysicalV3AdmissionConflict),
        }
        let changed = transaction
            .execute(
                "UPDATE pending_physical_v3_admissions
                    SET serve_state = 'public_first'
                  WHERE vehicle_id = ?1
                    AND snapshot_id = ?2
                    AND serve_state = 'blocked_rotation'
                    AND EXISTS (
                        SELECT 1 FROM retained_physical_v3_admissions AS retained
                         WHERE retained.vehicle_id = ?1
                           AND retained.receipt_id = ?3
                           AND retained.expires_at_ms > ?4
                    )",
                params![
                    vehicle_id.to_string(),
                    current.snapshot_id.to_string(),
                    retained_receipt_id,
                    now_ms,
                ],
            )
            .map_err(StoreError::PublishManifest)?;
        if changed != 1 {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        self.commit_physical_v3_activation(transaction, vehicle_id, current.snapshot_id)?;
        Ok(current)
    }

    fn commit_physical_v3_activation(
        &self,
        transaction: Transaction<'_>,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<(), StoreError> {
        if let Err(source) = crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueBeforeCommit,
        ) {
            drop(transaction);
            return if self.physical_v3_activation_is_exact(vehicle_id, snapshot_id)? {
                Err(StoreError::PhysicalV3AdmissionConflict)
            } else {
                Err(StoreError::CatalogueDurability(source))
            };
        }
        if transaction.commit().is_err() {
            return if self.physical_v3_activation_is_exact(vehicle_id, snapshot_id)? {
                Ok(())
            } else {
                Err(StoreError::PhysicalV3AdmissionConflict)
            };
        }
        if crate::durability_fault::check(
            crate::durability_fault::DurabilityFaultPoint::CatalogueAfterCommit,
        )
        .is_err()
            && !self.physical_v3_activation_is_exact(vehicle_id, snapshot_id)?
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        Ok(())
    }

    fn physical_v3_activation_is_exact(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM pending_physical_v3_admissions
                     WHERE vehicle_id = ?1
                       AND snapshot_id = ?2
                       AND serve_state = 'public_first'
                 )",
                params![vehicle_id.to_string(), snapshot_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    pub(crate) fn pending_physical_v3_admission_for_vehicle(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PendingPhysicalV3Admission>, StoreError> {
        self.pending_physical_v3_admission_for_vehicle_with_file_digests(
            vehicle_id,
            true,
            PhysicalV3AdmissionVisibility::Any,
        )
    }

    /// Resolve the exact private publication state while rechecking every
    /// current and retained object. A blocked successor is returned with
    /// its immediate unexpired prior receipt so a production caller can finish the
    /// already-committed rotation instead of attempting a third head.
    ///
    /// A missing or damaged pack of a public head is not an error here: the
    /// caller publishes a complete snapshot, which replaces that head without
    /// reading it. A blocked successor was never public, so its packs and
    /// those of its prior receipt must all verify.
    pub(crate) fn physical_v3_publication_base_for_vehicle_at(
        &self,
        vehicle_id: Uuid,
        now_ms: i64,
    ) -> Result<PhysicalV3PublicationBase, StoreError> {
        let Some(head) =
            self.stored_physical_v3_head(vehicle_id, true, PhysicalV3AdmissionVisibility::Any)?
        else {
            return Ok(PhysicalV3PublicationBase { state: PhysicalV3PublicationState::Empty, intact: true });
        };
        let StoredPhysicalV3Head { admission: current, damaged_pack, .. } = head;
        let connection = self.open_read_only_connection()?;
        let serve_state: String = connection
            .query_row(
                "SELECT serve_state FROM pending_physical_v3_admissions
                  WHERE vehicle_id = ?1 AND snapshot_id = ?2",
                params![vehicle_id.to_string(), current.snapshot_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        match serve_state.as_str() {
            "public_first" => {
                if let Some(pack) = damaged_pack {
                    tracing::warn!(%pack, "a pack file of the current physical head is missing or damaged; this publication replaces the head");
                }
                Ok(PhysicalV3PublicationBase {
                    state: PhysicalV3PublicationState::Public(current),
                    intact: damaged_pack.is_none(),
                })
            }
            "blocked_rotation" => {
                if let Some(pack) = damaged_pack {
                    return Err(physical_v3_head_pack_damaged(pack));
                }
                let receipt_id = self
                    .immediate_retained_physical_v3_receipt(vehicle_id, current.head_sequence)?
                    .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
                let retained = self
                    .retained_physical_v3_admission_for_receipt_at(
                        vehicle_id,
                        &receipt_id,
                        now_ms,
                        true,
                    )?
                    .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
                Ok(PhysicalV3PublicationBase {
                    state: PhysicalV3PublicationState::Blocked { current, retained },
                    intact: true,
                })
            }
            _ => Err(StoreError::PhysicalV3AdmissionConflict),
        }
    }

    /// [`Self::physical_v3_publication_base_for_vehicle_at`] for a head whose
    /// packs must all verify.
    #[cfg(test)]
    pub(crate) fn physical_v3_publication_state_for_vehicle_at(
        &self,
        vehicle_id: Uuid,
        now_ms: i64,
    ) -> Result<PhysicalV3PublicationState, StoreError> {
        let base = self.physical_v3_publication_base_for_vehicle_at(vehicle_id, now_ms)?;
        if base.intact {
            Ok(base.state)
        } else {
            Err(StoreError::PhysicalV3AdmissionConflict)
        }
    }

    /// The blocked head's direct predecessor is the latest retained sequence
    /// below it. Older unexpired receipts remain available for signed rebases.
    fn immediate_retained_physical_v3_receipt(
        &self,
        vehicle_id: Uuid,
        current_sequence: u64,
    ) -> Result<Option<String>, StoreError> {
        let current_sequence = i64::try_from(current_sequence)
            .map_err(|_| StoreError::InvalidStoredSequence)?;
        self.open_read_only_connection()?
            .query_row(
                "SELECT receipt_id FROM retained_physical_v3_admissions
                  WHERE vehicle_id = ?1 AND head_sequence < ?2
                  ORDER BY head_sequence DESC LIMIT 1",
                params![vehicle_id.to_string(), current_sequence],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)
    }

    /// Load the currently bound marker and exact pack metadata for a control
    /// response without reading every pack body. Pack GET verifies its one
    /// bounded body before serving bytes.
    ///
    /// This is the served head of the negotiated 1.4 route (and of 1.3 on a
    /// 2.2 base). Once the vehicle has any of the import seam, only a head
    /// the importer planned with the seam is served (M03-T21); a raw copy of
    /// the source is not, and clients then find no physical base.
    pub(crate) fn pending_physical_v3_control_admission_for_vehicle(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PendingPhysicalV3Admission>, StoreError> {
        self.pending_physical_v3_admission_for_vehicle_with_file_digests(
            vehicle_id,
            false,
            PhysicalV3AdmissionVisibility::Served,
        )
    }

    /// Whether a physical head may be served (M03-T21, review REV-CX-M03-T19
    /// finding 1): always for a vehicle without the import seam; for a
    /// vehicle with any of it only when the importer planned the head with
    /// the seam. The control head, the snapshot packs and the changed sets
    /// (by their target) all apply this one check.
    fn physical_v3_admission_served(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        self.physical_v3_admission_served_in(&connection, vehicle_id, snapshot_id)
    }

    /// [`Self::physical_v3_admission_served`] on a connection the caller
    /// holds, so a transaction can apply it to the state it writes in.
    fn physical_v3_admission_served_in(
        &self,
        connection: &Connection,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<bool, StoreError> {
        let vehicle_key = vehicle_id.to_string();
        // Issue #60: once an import with a publication intent commits, only
        // the head published for that import revision is served.
        if !physical_v3_import_revision_serves_in(connection, vehicle_id, snapshot_id) {
            tracing::info!(
                %vehicle_id,
                %snapshot_id,
                "physical 1.4 head refused: a committed import has not published its head yet"
            );
            return Ok(false);
        }
        // M03-T27b: only while the repair layer the head was planned with is
        // the vehicle's, with or without the seam. A head without a record
        // was planned with none, so a store without repairs serves as before.
        if !physical_v3_repair_layer_serves_in(connection, vehicle_id, snapshot_id)? {
            tracing::info!(
                %vehicle_id,
                %snapshot_id,
                "physical 1.4 head refused: it was planned with another repair layer than the \
                 vehicle's; the next plan applies the current one"
            );
            return Ok(false);
        }
        if !import_seam_present_in_connection(connection, &vehicle_key)? {
            return Ok(true);
        }
        let snapshot = snapshot_id.to_string();
        if !physical_v3_seam_planned_in_connection(connection, vehicle_id)?.contains(&snapshot) {
            return Ok(false);
        }
        // M03-T22: a handback the store's coverage lacks (its write failed)
        // refuses every planned head until the coverage is reconciled.
        if coverage_unreconciled_in(connection, &self.database_path)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?
        {
            tracing::info!(
                %vehicle_id,
                %snapshot_id,
                "physical 1.4 head refused: a window's handback has not reached the store's \
                 coverage yet"
            );
            return Ok(false);
        }
        // M03-T22: only while the coverage it was planned with is the
        // vehicle's coverage; a window handed back since refuses it until a
        // handback or an import plans the head again.
        let planned_with = physical_v3_seam_coverage_in_connection(connection, vehicle_id)?
            .remove(&snapshot);
        let current = closed_coverage_digest_for_vehicle(connection, &vehicle_key)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        let served = planned_with.as_deref() == Some(current.as_str());
        if !served {
            tracing::info!(
                %vehicle_id,
                %snapshot_id,
                "physical 1.4 head refused: it was planned with other coverage than the \
                 vehicle's; a handback or the next import plans it again"
            );
        }
        Ok(served)
    }

    /// Whether the store's coverage still lacks a handback this process
    /// failed to write (M03-T22): nothing may be planned from it.
    pub(crate) fn collection_coverage_unreconciled(&self) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        coverage_unreconciled_in(&connection, &self.database_path)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)
    }

    /// Whether the vehicle's current physical head is served (M03-T22). One
    /// with a missing or truncated pack is not: the next plan replaces it.
    pub(crate) fn physical_v3_current_head_served(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<bool>, StoreError> {
        let Some(head) =
            self.stored_physical_v3_head(vehicle_id, false, PhysicalV3AdmissionVisibility::PublicMarker)?
        else {
            return Ok(None);
        };
        if let Some(pack) = head.damaged_pack {
            tracing::warn!(%pack, "a pack file of the current physical head is missing or truncated; the head is withheld until it is published again");
            return Ok(Some(false));
        }
        self.physical_v3_admission_served(vehicle_id, head.admission.snapshot_id)
            .map(Some)
    }

    /// [`Self::physical_v3_current_head_served`] for a caller that undoes
    /// rows when the answer is no. A missing or truncated pack is an error
    /// here: once the file is back, the head serves those rows again.
    pub(crate) fn physical_v3_intact_head_served(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<bool>, StoreError> {
        let Some(admission) = self.unserved_physical_v3_control_admission_for_vehicle(vehicle_id)?
        else {
            return Ok(None);
        };
        self.physical_v3_admission_served(vehicle_id, admission.snapshot_id)
            .map(Some)
    }

    /// Records `snapshot_id` as planned with the coverage the store holds now
    /// (closed windows): the store's own tests record heads this way.
    #[cfg(test)]
    pub(crate) fn record_physical_v3_seam_planned(
        &self,
        publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<(), StoreError> {
        let coverage = {
            let connection = self.open_read_only_connection()?;
            closed_coverage_digest_for_vehicle(&connection, &vehicle_id.to_string())
                .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?
        };
        self.record_physical_v3_seam_planned_with_coverage(
            publication_gate,
            vehicle_id,
            snapshot_id,
            &coverage,
        )
    }

    /// Records `snapshot_id` as a physical head of the vehicle that the importer
    /// planned with the import seam (M03-T21), or built from the Hub's own rows
    /// for a car never imported, before it publishes it, so a crash leaves at most
    /// an unused id. The list keeps only the heads the store still holds, and this
    /// one. `coverage` is the digest of the coverage the plan was made with
    /// (M03-T22): the head is served only while the vehicle's coverage has it.
    pub(crate) fn record_physical_v3_seam_planned_with_coverage(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        coverage: &str,
    ) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        Self::record_physical_v3_seam_planned_in(&transaction, vehicle_id, snapshot_id, coverage)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    fn record_physical_v3_seam_planned_in(
        connection: &Connection,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        coverage: &str,
    ) -> Result<(), StoreError> {
        let new = snapshot_id.to_string();
        let mut planned = physical_v3_seam_planned_in_connection(connection, vehicle_id)?;
        planned.insert(new.clone());
        let mut kept = std::collections::BTreeSet::new();
        for id in planned {
            let held: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM pending_physical_v3_admissions
                                    WHERE vehicle_id = ?1 AND snapshot_id = ?2)
                         OR EXISTS(SELECT 1 FROM retained_physical_v3_admissions
                                    WHERE vehicle_id = ?1 AND snapshot_id = ?2)",
                    params![vehicle_id.to_string(), id],
                    |row| row.get(0),
                )
                .map_err(StoreError::Query)?;
            if held || id == new {
                kept.insert(id);
            }
        }
        let mut coverages = physical_v3_seam_coverage_in_connection(connection, vehicle_id)?;
        coverages.retain(|id, _| kept.contains(id));
        coverages.insert(new, coverage.to_owned());
        let value = serde_json::to_string(&kept).map_err(StoreError::SerializeLifecycleRow)?;
        let coverages =
            serde_json::to_string(&coverages).map_err(StoreError::SerializeLifecycleRow)?;
        for (key, value) in [
            (physical_v3_seam_planned_key(vehicle_id), value),
            (physical_v3_seam_coverage_key(vehicle_id), coverages),
        ] {
            connection
                .execute(
                    "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, value],
                )
                .map_err(StoreError::Query)?;
        }
        Ok(())
    }

    /// The digests of the raw physical stage and the source sessions kept for
    /// the vehicle's handback (M03-T22), if any.
    pub(crate) fn physical_v3_kept(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PhysicalV3Kept>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                params![physical_v3_kept_key(vehicle_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        value
            .map(|value| {
                serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
            })
            .transpose()
    }

    /// The recorded inputs of the vehicle's planned physical head
    /// (M08-T19), if any; one that does not read back is none.
    pub(crate) fn physical_v3_handback_plan(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PhysicalV3HandbackPlan>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                params![physical_v3_handback_plan_key(vehicle_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some(plan) =
            value.and_then(|value| serde_json::from_str::<PhysicalV3HandbackPlan>(&value).ok())
        else {
            return Ok(None);
        };
        // Serving the planned head again needs its packs; without one of
        // them the plan is no answer, and the head is built again.
        if let Ok(Some(head)) =
            self.stored_physical_v3_head(vehicle_id, false, PhysicalV3AdmissionVisibility::Any)
            && head.damaged_pack.is_some()
        {
            return Ok(None);
        }
        // M03-T27b: a head planned with another repair layer than the
        // vehicle's is no answer, so a ledger change plans the head again.
        match Uuid::parse_str(&plan.snapshot_id) {
            Ok(snapshot_id)
                if !physical_v3_repair_layer_serves_in(&connection, vehicle_id, snapshot_id)? =>
            {
                Ok(None)
            }
            _ => Ok(Some(plan)),
        }
    }

    /// Records (or with `None` forgets) the inputs of the vehicle's planned
    /// physical head (M08-T19).
    pub(crate) fn record_physical_v3_handback_plan(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        plan: Option<&PhysicalV3HandbackPlan>,
    ) -> Result<(), StoreError> {
        let connection = self.open()?;
        match plan {
            Some(plan) => {
                let value =
                    serde_json::to_string(plan).map_err(StoreError::SerializeLifecycleRow)?;
                connection.execute(
                    "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![physical_v3_handback_plan_key(vehicle_id), value],
                )
            }
            None => connection.execute(
                "DELETE FROM hub_metadata WHERE key = ?1",
                params![physical_v3_handback_plan_key(vehicle_id)],
            ),
        }
        .map_err(StoreError::Query)?;
        Ok(())
    }

    /// Records the names before a handback creates files outside the gate.
    pub(crate) fn record_handback_candidate(
        &self,
        _run: &crate::import::source_db::importer::HandbackRunGuard<'_>,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        candidate: &HandbackCandidate,
    ) -> Result<(), StoreError> {
        candidate.validate()?;
        let value = serde_json::to_string(candidate).map_err(StoreError::SerializeLifecycleRow)?;
        self.open()?
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![format!("{HANDBACK_CANDIDATE_PREFIX}{vehicle_id}"), value],
            )
            .map_err(StoreError::Query)?;
        Ok(())
    }

    pub(crate) fn extend_handback_candidate(
        &self,
        _run: &crate::import::source_db::importer::HandbackRunGuard<'_>,
        _gate: &PublicationGate,
        vehicle_id: Uuid,
        run_id: Uuid,
        files: impl IntoIterator<Item = PathBuf>,
    ) -> Result<(), StoreError> {
        let key = format!("{HANDBACK_CANDIDATE_PREFIX}{vehicle_id}");
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let value = metadata_value_in(&transaction, &key)?
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let mut candidate: HandbackCandidate = serde_json::from_str(&value)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        if candidate.run_id != run_id {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        candidate.files.extend(files);
        candidate.validate()?;
        let value = serde_json::to_string(&candidate).map_err(StoreError::SerializeLifecycleRow)?;
        transaction
            .execute("UPDATE hub_metadata SET value = ?2 WHERE key = ?1", params![key, value])
            .map_err(StoreError::Query)?;
        transaction.commit().map_err(StoreError::Query)?;
        Ok(())
    }

    /// Remove the marker only after private scratch is gone and every linked
    /// object has either been adopted by the catalogue or safely cleaned.
    pub(crate) fn clear_handback_candidate(
        &self,
        _run: &crate::import::source_db::importer::HandbackRunGuard<'_>,
        _gate: &PublicationGate,
        vehicle_id: Uuid,
        run_id: Uuid,
    ) -> Result<(), StoreError> {
        let key = format!("{HANDBACK_CANDIDATE_PREFIX}{vehicle_id}");
        self.open()?
            .execute(
                "DELETE FROM hub_metadata WHERE key = ?1 AND json_extract(value, '$.run_id') = ?2",
                params![key, run_id.to_string()],
            )
            .map_err(StoreError::Query)?;
        Ok(())
    }

    pub(crate) fn handback_candidate_files(&self) -> Result<Option<HashSet<PathBuf>>, StoreError> {
        handback_candidate_files_in(&self.open_read_only_connection()?)
    }

    pub(crate) fn has_handback_candidates(&self) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM hub_metadata WHERE key GLOB ?1)",
                [HANDBACK_CANDIDATE_KEYS],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    /// The snapshot id of the vehicle's current public physical head, served
    /// or not, without reading its packs (M08-T19).
    pub(crate) fn physical_v3_current_snapshot_id(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<Uuid>, StoreError> {
        Ok(self
            .unserved_physical_v3_control_admission_for_vehicle(vehicle_id)?
            .map(|admission| admission.snapshot_id))
    }

    /// The vehicles with a kept physical stage (M03-T22).
    pub(crate) fn physical_v3_kept_vehicles(&self) -> Result<Vec<Uuid>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let mut statement = connection
            .prepare("SELECT key FROM hub_metadata WHERE key LIKE 'physical_v3_kept:%' ORDER BY key")
            .map_err(StoreError::Query)?;
        let keys = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        Ok(keys
            .iter()
            .filter_map(|key| key.strip_prefix("physical_v3_kept:")?.parse().ok())
            .collect())
    }

    /// Records (or with `None` forgets) the stage and source kept for the
    /// vehicle's handback (M03-T22); replaced on each import.
    pub(crate) fn record_physical_v3_kept(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        kept: Option<&PhysicalV3Kept>,
    ) -> Result<(), StoreError> {
        let connection = self.open()?;
        match kept {
            Some(kept) => {
                let value =
                    serde_json::to_string(kept).map_err(StoreError::SerializeLifecycleRow)?;
                connection.execute(
                    "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![physical_v3_kept_key(vehicle_id), value],
                )
            }
            None => connection.execute(
                "DELETE FROM hub_metadata WHERE key = ?1",
                params![physical_v3_kept_key(vehicle_id)],
            ),
        }
        .map_err(StoreError::Query)?;
        Ok(())
    }

    /// Replaces the vehicle's kept record in one transaction (DEC-250): only
    /// when the record now is `expected` (`None`: absent), to `kept`
    /// (`None`: forgotten), and with `clear_plan` its recorded plan inputs
    /// go in the same commit. Returns whether it replaced the record; the
    /// files the record names are the caller's, written durably before and
    /// removed only after.
    pub(crate) fn swap_physical_v3_kept(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        expected: Option<&PhysicalV3Kept>,
        kept: Option<&PhysicalV3Kept>,
        clear_plan: bool,
    ) -> Result<bool, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Query)?;
        let current: Option<String> = transaction
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                params![physical_v3_kept_key(vehicle_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let current = current
            .map(|value| {
                serde_json::from_str::<PhysicalV3Kept>(&value)
                    .map_err(|_| StoreError::PhysicalV3AdmissionConflict)
            })
            .transpose()?;
        if current.as_ref() != expected {
            return Ok(false);
        }
        match kept {
            Some(kept) => {
                let value =
                    serde_json::to_string(kept).map_err(StoreError::SerializeLifecycleRow)?;
                transaction.execute(
                    "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![physical_v3_kept_key(vehicle_id), value],
                )
            }
            None => transaction.execute(
                "DELETE FROM hub_metadata WHERE key = ?1",
                params![physical_v3_kept_key(vehicle_id)],
            ),
        }
        .map_err(StoreError::Query)?;
        if clear_plan {
            transaction
                .execute(
                    "DELETE FROM hub_metadata WHERE key = ?1",
                    params![physical_v3_handback_plan_key(vehicle_id)],
                )
                .map_err(StoreError::Query)?;
        }
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    }

    /// Every kept-archive file the catalogue references (backup selection,
    /// DEC-250). A record that does not read back is refused.
    pub(crate) fn physical_v3_kept_files(&self) -> Result<Vec<PhysicalV3KeptFile>, StoreError> {
        physical_v3_kept_files_in(&self.open_read_only_connection()?)
    }

    /// The import seam planned at a handback from the kept source sessions
    /// and the coverage now (M03-T22). It commits the Hub's side of the plan
    /// only when the plan restates no source row; otherwise nothing is
    /// applied. Returns the plan and whether it committed. Planning takes no
    /// write lock (PG-2); only applying an accepted plan does.
    /// The returned rows are read from the snapshot the seam
    /// was planned from (PG-2): a writer committing after the seam adds
    /// nothing to them, so a head planned with them holds only rows the seam
    /// decided, and later rows reach the next head.
    pub(crate) fn import_seam_for_handback_with_stored_rows(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        car_id: i64,
        drives: &[ProjectionDrive],
        charges: &[crate::hub_pack::ProjectionCharge],
    ) -> Result<(ImportSeamDryRun, bool, ImportSeamStoredRows), StoreError> {
        let run = self.import_seam_ahead_of_packs(
            vehicle_id,
            car_id,
            drives,
            charges,
            true,
            |_, _, run| {
                Ok(run.ahead.restated_drives.is_empty() && run.ahead.restated_charges.is_empty())
            },
        )?;
        let stored = run.stored.ok_or(StoreError::ImportGenerationConflict)?;
        Ok((run.run, run.committed, stored))
    }

    /// Plan the seam and its projected Hub rows from one DEFERRED snapshot,
    /// with no commitment or publication gate required.
    pub(crate) fn dry_run_handback_with_rows(
        &self,
        vehicle_id: Uuid,
        car_id: i64,
        drives: &[ProjectionDrive],
        charges: &[crate::hub_pack::ProjectionCharge],
    ) -> Result<(ImportSeamDryRun, ImportSeamStoredRows), StoreError> {
        let planned = self.import_seam_for_windows(
            vehicle_id, car_id, drives, charges,
            SeamSnapshotOptions { stored_rows: true, closed_windows_only: true },
            |_, _, _| Ok(false),
        )?;
        Ok((planned.run, planned.stored.ok_or(StoreError::ImportGenerationConflict)?))
    }

    /// Replan and commit only if the seam still agrees with the pack plan
    /// BUILD used. Collector rows outside closed coverage can advance while
    /// BUILD runs; the returned head still belongs to BUILD's read snapshot.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_handback_seam(
        &self,
        _gate: &PublicationGate,
        vehicle_id: Uuid,
        car_id: i64,
        drives: &[ProjectionDrive],
        charges: &[crate::hub_pack::ProjectionCharge],
        expected: &crate::import::source_db::seam::SeamPackPlan,
        span: Option<(i64, i64)>,
    ) -> Result<bool, StoreError> {
        let coverage = coverage_digest(expected.coverage().intervals());
        let digest = expected.digest_within(span);
        let checked = self.import_seam_for_windows(
            vehicle_id, car_id, drives, charges,
            SeamSnapshotOptions { stored_rows: false, closed_windows_only: true },
            |_, _, run| {
                Ok(run.ahead.restated_drives.is_empty()
                    && run.ahead.restated_charges.is_empty()
                    && run.ahead.packs.digest_within(span) == digest
                    && coverage_digest(run.ahead.packs.coverage().intervals()) == coverage)
            },
        )?;
        Ok(checked.committed)
    }

    /// The current physical head as its publisher checks it, served or not.
    fn unserved_physical_v3_control_admission_for_vehicle(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PendingPhysicalV3Admission>, StoreError> {
        self.pending_physical_v3_admission_for_vehicle_with_file_digests(
            vehicle_id,
            false,
            PhysicalV3AdmissionVisibility::PublicMarker,
        )
    }

    /// The current physical head with every pack file in place.
    fn pending_physical_v3_admission_for_vehicle_with_file_digests(
        &self,
        vehicle_id: Uuid,
        verify_file_digests: bool,
        visibility: PhysicalV3AdmissionVisibility,
    ) -> Result<Option<PendingPhysicalV3Admission>, StoreError> {
        let Some(head) = self.stored_physical_v3_head(vehicle_id, verify_file_digests, visibility)?
        else {
            return Ok(None);
        };
        if let Some(pack) = head.damaged_pack {
            return Err(physical_v3_head_pack_damaged(pack));
        }
        Ok(head.visible.then_some(head.admission))
    }

    /// The current physical head as the catalogue holds it. An inconsistent
    /// catalogue is an error; a pack file that is missing, has another size or
    /// (with `verify_file_digests`) other bytes is named in the result, so a
    /// publisher can replace the head.
    fn stored_physical_v3_head(
        &self,
        vehicle_id: Uuid,
        verify_file_digests: bool,
        visibility: PhysicalV3AdmissionVisibility,
    ) -> Result<Option<StoredPhysicalV3Head>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let row = transaction
            .query_row(
                "SELECT admission.snapshot_id, admission.installation_id,
                        admission.account_id, admission.selected_car_id,
                        admission.profile,
                        admission.head_sequence, admission.chunk_count,
                        admission.manifest_sha256, admission.ordered_chunks_sha256,
                        admission.receipt_id, admission.manifest_json,
                        admission.serve_state
                   FROM pending_physical_v3_admissions AS admission
                  WHERE admission.vehicle_id = ?1",
                [vehicle_id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, String>(9)?,
                        row.get::<_, Vec<u8>>(10)?,
                        row.get::<_, String>(11)?,
                    ))
                },
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((
            snapshot_id,
            installation_id,
            account_id,
            selected_car_id,
            profile,
            head_sequence,
            chunk_count,
            manifest_sha256,
            ordered_chunks_sha256,
            receipt_id,
            manifest_json,
            serve_state,
        )) = row
        else {
            return Ok(None);
        };
        if visibility != PhysicalV3AdmissionVisibility::Any && serve_state != "public_first" {
            return Err(StoreError::PhysicalV3SecondHeadUnsupported(vehicle_id));
        }
        if serve_state != "public_first" && serve_state != "blocked_rotation" {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let manifest: SyncManifest = serde_json::from_slice(&manifest_json)
            .map_err(StoreError::DeserializeManifest)?;
        validate_pending_physical_v3_manifest(&manifest)?;
        let computed = physical_v3_admission_from_manifest(&manifest, selected_car_id)?;
        let stored_matches = profile == HUB_SYNC_V1_1_3_PROFILE
            && vehicle_id == computed.vehicle_id
            && snapshot_id == computed.snapshot_id.to_string()
            && installation_id == computed.installation_id.to_string()
            && account_id == computed.account_id.to_string()
            && u64::try_from(head_sequence).ok() == Some(computed.head_sequence)
            && u32::try_from(chunk_count).ok() == Some(computed.chunk_count)
            && manifest_sha256 == computed.manifest_sha256.to_string()
            && ordered_chunks_sha256 == computed.ordered_chunks_sha256.to_string()
            && receipt_id == computed.receipt_id;
        if !stored_matches {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let current_binding = Self::physical_projection_binding_in(&transaction, vehicle_id)
            .map_err(|_| StoreError::PhysicalV3AdmissionInvalid)?;
        if self.installation_id()? != computed.installation_id
            || !self.vehicle_is_active(vehicle_id)?
            || current_binding
                != (ProjectionBinding {
                    installation_id: computed.installation_id,
                    account_id: computed.account_id,
                    vehicle_id: computed.vehicle_id,
                    generation: computed.manifest.generation,
                    selected_car_id: computed.selected_car_id,
                })
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        #[cfg(test)]
        if let Some(publish) = ROTATE_DURING_PHYSICAL_ADMISSION_READ.with(|hook| hook.take()) {
            publish();
        }
        let pack_rows = transaction
            .prepare(
                "SELECT ordinal, sha256, relative_path,
                        compressed_bytes, uncompressed_bytes
                   FROM pending_physical_v3_packs
                  WHERE snapshot_id = ?1 ORDER BY ordinal",
            )
            .map_err(StoreError::Query)?
            .query_map([computed.snapshot_id.to_string()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        // The revision and the manifest must come from the same catalogue
        // snapshot. A concurrent import can make a perfectly valid manifest
        // look stale if its revision is read on a second connection.
        let visible = visibility != PhysicalV3AdmissionVisibility::Served
            || self.physical_v3_admission_served_in(&transaction, vehicle_id, computed.snapshot_id)?;
        // Packs are digest-named and immutable: release the snapshot before the
        // stat and hash loop so it does not pin the WAL.
        drop(transaction);
        if pack_rows.len() != manifest.chunks.len() {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let mut damaged_pack = None;
        for (stored, pack) in pack_rows.iter().zip(&manifest.chunks) {
            let expected = (
                i64::from(pack.ordinal),
                pack.sha256.to_string(),
                pack.relative_path.clone(),
                i64::try_from(pack.compressed_bytes).map_err(|_| StoreError::PackSizeTooLarge)?,
                i64::try_from(pack.uncompressed_bytes)
                    .map_err(|_| StoreError::PackSizeTooLarge)?,
            );
            if stored != &expected {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            // One bad file settles the head; the rows above are still checked.
            if damaged_pack.is_some() {
                continue;
            }
            let path = self
                .packs_dir
                .join("sha256")
                .join(format!("{}.sqlite.zst", pack.sha256));
            let present = fs::symlink_metadata(&path).is_ok_and(|metadata| {
                metadata.file_type().is_file() && metadata.len() == pack.compressed_bytes
            });
            if !present {
                damaged_pack = Some(pack.sha256);
            } else if verify_file_digests {
                let authentic =
                    sha256_file_hex(&path).is_ok_and(|digest| digest == pack.sha256.to_string());
                #[cfg(test)]
                crate::hub_pack::record_verification("admission-pack-digest", pack.sha256, authentic);
                if !authentic {
                    damaged_pack = Some(pack.sha256);
                }
            }
        }
        Ok(Some(StoredPhysicalV3Head { admission: computed, visible, damaged_pack }))
    }

    /// Resolve one exact pack from a currently valid private physical
    /// admission without adding it to the generic sync catalogue. The caller
    /// must still buffer and verify the bounded body before serving those exact
    /// immutable bytes.
    ///
    /// The owning vehicle is resolved inside the query: in a device scope a
    /// head that no granted vehicle owns is `Ok(None)`, as for an unknown pack.
    /// Routes use the cached form below; this uncached one is the test baseline.
    #[cfg(test)]
    pub(crate) fn pending_physical_v3_pack_for_digest(
        &self,
        digest: Sha256Digest,
        scope: VehicleScope,
    ) -> Result<Option<StoredPack>, StoreError> {
        self.pending_physical_v3_pack_for_digest_with(digest, scope, None)
    }

    /// [`Self::pending_physical_v3_pack_for_digest`] reading the vehicle's
    /// served head through `heads` when one is given: the head is loaded and
    /// verified once and reused until the catalogue changes, instead of on
    /// every pack request. The grant filter and the head's membership of the
    /// digest are still decided on every call.
    pub(crate) fn pending_physical_v3_pack_for_digest_with(
        &self,
        digest: Sha256Digest,
        scope: VehicleScope,
        heads: Option<&ServedHeadCache>,
    ) -> Result<Option<StoredPack>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let vehicle_id = connection
            .query_row(
                "SELECT admission.vehicle_id
                  FROM pending_physical_v3_packs AS pack
                   JOIN pending_physical_v3_admissions AS admission
                     ON admission.snapshot_id = pack.snapshot_id
                  WHERE pack.sha256 = ?1
                    AND admission.serve_state = 'public_first'
                    AND (?2 IS NULL OR EXISTS (SELECT 1 FROM device_vehicle_grants AS grants
                                                WHERE grants.device_id = ?2
                                                  AND grants.vehicle_id = admission.vehicle_id))",
                params![digest.to_string(), scope.grant_device_param()],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        drop(connection);
        #[cfg(test)]
        if let Some(rotate) = ROTATE_DURING_PHYSICAL_PACK_LOOKUP.with(|hook| hook.take()) {
            rotate();
        }
        let Some(vehicle_id) = vehicle_id else {
            return Ok(None);
        };
        let vehicle_id = vehicle_id
            .parse::<Uuid>()
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        let state = match heads {
            Some(heads) => heads.served_head(self, vehicle_id)?,
            None => self.load_served_physical_v3_head(vehicle_id)?,
        };
        let head = match state {
            ServedHeadState::Served(head) => head,
            ServedHeadState::Withheld => return Ok(None),
            // The digest named this head a moment ago and it is gone.
            ServedHeadState::Absent => return Err(StoreError::PhysicalV3AdmissionConflict),
        };
        let pack = head
            .chunk(digest)
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        Ok(Some(StoredPack {
            digest,
            compressed_bytes: pack.compressed_bytes,
            path: self
                .packs_dir
                .join("sha256")
                .join(format!("{digest}.sqlite.zst")),
        }))
    }

    /// The vehicle's physical head, read and verified from the catalogue.
    fn load_served_physical_v3_head(
        &self,
        vehicle_id: Uuid,
    ) -> Result<ServedHeadState, StoreError> {
        let Some(admission) =
            self.unserved_physical_v3_control_admission_for_vehicle(vehicle_id)?
        else {
            return Ok(ServedHeadState::Absent);
        };
        if !physical_v3_admission_is_public(&admission)
            || !self.physical_v3_admission_served(vehicle_id, admission.snapshot_id)?
        {
            return Ok(ServedHeadState::Withheld);
        }
        Ok(ServedHeadState::Served(std::sync::Arc::new(
            ServedPhysicalHead::from_admission(&admission),
        )))
    }

    pub(crate) fn retained_physical_v3_admission_for_receipt_at(
        &self,
        vehicle_id: Uuid,
        receipt_id: &str,
        now_ms: i64,
        verify_file_digests: bool,
    ) -> Result<Option<RetainedPhysicalV3Admission>, StoreError> {
        if !(0..=9_007_199_254_740_991).contains(&now_ms) {
            return Err(StoreError::PhysicalV3RetentionInvalid);
        }
        let connection = self.open_read_only_connection()?;
        let row = connection
            .query_row(
                "SELECT snapshot_id, installation_id, account_id, generation,
                        selected_car_id, profile, head_sequence, chunk_count,
                        manifest_sha256, ordered_chunks_sha256,
                        retained_at_ms, expires_at_ms, manifest_json
                   FROM retained_physical_v3_admissions
                  WHERE vehicle_id = ?1 AND receipt_id = ?2 AND expires_at_ms > ?3",
                params![vehicle_id.to_string(), receipt_id, now_ms],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, String>(9)?,
                        row.get::<_, i64>(10)?,
                        row.get::<_, i64>(11)?,
                        row.get::<_, Vec<u8>>(12)?,
                    ))
                },
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((
            snapshot_id,
            installation_id,
            account_id,
            generation,
            selected_car_id,
            profile,
            head_sequence,
            chunk_count,
            manifest_sha256,
            ordered_chunks_sha256,
            retained_at_ms,
            expires_at_ms,
            manifest_json,
        )) = row
        else {
            return Ok(None);
        };
        let manifest: SyncManifest = serde_json::from_slice(&manifest_json)
            .map_err(StoreError::DeserializeManifest)?;
        validate_pending_physical_v3_manifest(&manifest)?;
        let computed = physical_v3_admission_from_manifest(&manifest, selected_car_id)?;
        if profile != HUB_SYNC_V1_1_3_PROFILE
            || vehicle_id != computed.vehicle_id
            || receipt_id != computed.receipt_id
            || snapshot_id != computed.snapshot_id.to_string()
            || installation_id != computed.installation_id.to_string()
            || account_id != computed.account_id.to_string()
            || u64::try_from(generation).ok() != Some(computed.manifest.generation)
            || u64::try_from(head_sequence).ok() != Some(computed.head_sequence)
            || u32::try_from(chunk_count).ok() != Some(computed.chunk_count)
            || manifest_sha256 != computed.manifest_sha256.to_string()
            || ordered_chunks_sha256 != computed.ordered_chunks_sha256.to_string()
            || retained_at_ms < 0
            || expires_at_ms <= retained_at_ms
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let current_binding = self
            .physical_projection_binding(vehicle_id)
            .map_err(|_| StoreError::PhysicalV3AdmissionInvalid)?;
        if self.installation_id()? != computed.installation_id
            || !self.vehicle_is_active(vehicle_id)?
            || current_binding
                != (ProjectionBinding {
                    installation_id: computed.installation_id,
                    account_id: computed.account_id,
                    vehicle_id: computed.vehicle_id,
                    generation: computed.manifest.generation,
                    selected_car_id: computed.selected_car_id,
                })
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
        let pack_rows = connection
            .prepare(
                "SELECT ordinal, sha256, relative_path,
                        compressed_bytes, uncompressed_bytes
                   FROM retained_physical_v3_packs
                  WHERE receipt_id = ?1 ORDER BY ordinal",
            )
            .map_err(StoreError::Query)?
            .query_map([receipt_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        if pack_rows.len() != manifest.chunks.len() {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        for (stored, pack) in pack_rows.iter().zip(&manifest.chunks) {
            let expected = (
                i64::from(pack.ordinal),
                pack.sha256.to_string(),
                pack.relative_path.clone(),
                i64::try_from(pack.compressed_bytes).map_err(|_| StoreError::PackSizeTooLarge)?,
                i64::try_from(pack.uncompressed_bytes)
                    .map_err(|_| StoreError::PackSizeTooLarge)?,
            );
            if stored != &expected {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            let path = self
                .packs_dir
                .join("sha256")
                .join(format!("{}.sqlite.zst", pack.sha256));
            let metadata = fs::symlink_metadata(&path)
                .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
            if !metadata.file_type().is_file() || metadata.len() != pack.compressed_bytes {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            if verify_file_digests {
                let authentic = sha256_file_hex(&path)
                    .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?
                    == pack.sha256.to_string();
                #[cfg(test)]
                crate::hub_pack::record_verification("retained-pack-digest", pack.sha256, authentic);
                if !authentic {
                    return Err(StoreError::PhysicalV3AdmissionConflict);
                }
            }
        }
        Ok(Some(RetainedPhysicalV3Admission {
            admission: computed,
            retained_at_ms,
            expires_at_ms,
        }))
    }
}

fn insert_pending_physical_v3_admission(
    transaction: &Transaction<'_>,
    admission: &PendingPhysicalV3Admission,
    serve_state: &'static str,
) -> Result<(), StoreError> {
    let manifest_json =
        serde_json::to_vec(&admission.manifest).map_err(StoreError::SerializeManifest)?;
    transaction
        .execute(
            "INSERT INTO pending_physical_v3_admissions(
                vehicle_id, snapshot_id, installation_id, account_id,
                selected_car_id, profile, head_sequence, chunk_count,
                manifest_sha256, ordered_chunks_sha256, receipt_id,
                manifest_json, serve_state
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                admission.vehicle_id.to_string(),
                admission.snapshot_id.to_string(),
                admission.installation_id.to_string(),
                admission.account_id.to_string(),
                admission.selected_car_id,
                HUB_SYNC_V1_1_3_PROFILE,
                i64::try_from(admission.head_sequence)
                    .map_err(|_| StoreError::SequenceTooLarge)?,
                i64::from(admission.chunk_count),
                admission.manifest_sha256.to_string(),
                admission.ordered_chunks_sha256.to_string(),
                admission.receipt_id.as_str(),
                manifest_json,
                serve_state,
            ],
        )
        .map_err(StoreError::PublishManifest)?;
    record_physical_v3_admitted_head_commitment(transaction, admission)?;
    for pack in &admission.manifest.chunks {
        transaction
            .execute(
                "INSERT INTO pending_physical_v3_packs(
                    sha256, snapshot_id, ordinal, relative_path,
                    compressed_bytes, uncompressed_bytes
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    pack.sha256.to_string(),
                    admission.snapshot_id.to_string(),
                    i64::from(pack.ordinal),
                    pack.relative_path,
                    i64::try_from(pack.compressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                    i64::try_from(pack.uncompressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                ],
            )
            .map_err(StoreError::PublishManifest)?;
    }
    Ok(())
}

fn insert_physical_v3_delta_transition(
    transaction: &Transaction<'_>,
    prior: &PendingPhysicalV3Admission,
    target: &PendingPhysicalV3Admission,
    delta: &crate::sync::physical_delta_pack::StagedPhysicalDelta,
    packs_dir: &std::path::Path,
) -> Result<(), StoreError> {
    if delta.vehicle_id != target.vehicle_id
        || delta.base_receipt_id != prior.receipt_id
        || delta.target_receipt_id != target.receipt_id
        || delta.packs.is_empty() || delta.packs.len() > 64
        || delta.total_rows == 0 || delta.total_rows > 2_000_000
        || delta.impacted_roots_count > 10_000
        || delta.receipt_json.len() > 2_097_152
    {
        return Err(StoreError::PhysicalV3AdmissionInvalid);
    }
    let receipt: serde_json::Value = serde_json::from_slice(&delta.receipt_json)
        .map_err(|_| StoreError::PhysicalV3AdmissionInvalid)?;
    if receipt.get("kind").and_then(serde_json::Value::as_str) != Some("physical_changed_set")
        || receipt.pointer("/base/receipt_id").and_then(serde_json::Value::as_str)
            != Some(prior.receipt_id.as_str())
        || receipt.pointer("/target/receipt_id").and_then(serde_json::Value::as_str)
            != Some(target.receipt_id.as_str())
        || receipt.pointer("/base/manifest_sha256").and_then(serde_json::Value::as_str)
            != Some(delta.base_manifest_signed_sha256.to_string().as_str())
        || receipt.pointer("/target/manifest_sha256").and_then(serde_json::Value::as_str)
            != Some(delta.target_manifest_signed_sha256.to_string().as_str())
    {
        return Err(StoreError::PhysicalV3AdmissionInvalid);
    }
    let total_compressed: u64 = delta.packs.iter().map(|pack| pack.compressed_bytes).sum();
    let total_uncompressed: u64 = delta.packs.iter().map(|pack| pack.uncompressed_bytes).sum();
    if total_compressed > 268_435_456 || total_uncompressed > 2_147_483_648 {
        return Err(StoreError::PhysicalV3AdmissionInvalid);
    }
    for (index,pack) in delta.packs.iter().enumerate() {
        if pack.ordinal as usize != index || pack.compressed_bytes == 0
            || pack.compressed_bytes > 16_777_216 || pack.uncompressed_bytes == 0
            || pack.uncompressed_bytes > 268_435_456
            || pack.path != packs_dir.join("sha256").join(format!("{}.sqlite.zst",pack.sha256))
            || {
                let authentic = crate::sync::physical_delta_pack::verified_immutable_pack(
                    &pack.path, pack.compressed_bytes, pack.sha256, 16_777_216,
                ).is_ok();
                #[cfg(test)]
                crate::hub_pack::record_verification("delta-pack-digest", pack.sha256, authentic);
                !authentic
            }
        {
            return Err(StoreError::PhysicalV3AdmissionInvalid);
        }
    }
    transaction.execute(
        "INSERT INTO physical_v3_delta_transitions(
            target_receipt_id,base_receipt_id,vehicle_id,
            base_manifest_signed_sha256,target_manifest_signed_sha256,receipt_json,
            chunk_count,total_compressed_bytes,total_uncompressed_bytes,total_rows,impacted_roots_count
         ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![target.receipt_id,prior.receipt_id,target.vehicle_id.to_string(),
            delta.base_manifest_signed_sha256.to_string(),delta.target_manifest_signed_sha256.to_string(),
            delta.receipt_json,delta.packs.len() as i64,total_compressed as i64,
            total_uncompressed as i64,delta.total_rows as i64,delta.impacted_roots_count as i64],
    ).map_err(StoreError::PublishManifest)?;
    record_physical_v3_head_commitment(transaction, target, &receipt)?;
    for pack in &delta.packs {
        transaction.execute(
            "INSERT INTO physical_v3_delta_packs
             (target_receipt_id,ordinal,sha256,relative_path,compressed_bytes,uncompressed_bytes)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![target.receipt_id,i64::from(pack.ordinal),pack.sha256.to_string(),
                format!("/v1/packs/sha256/{}.sqlite.zst",pack.sha256),
                pack.compressed_bytes as i64,pack.uncompressed_bytes as i64],
        ).map_err(StoreError::PublishManifest)?;
    }
    Ok(())
}

/// The head a hand-back plan replaces, as [`PlanBasis`] records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlanBasisHead {
    pub(crate) snapshot_id: Uuid,
    pub(crate) head_sequence: u64,
    pub(crate) receipt_id: String,
    /// `blocked_rotation` (a rotation committed but not yet activated), else
    /// `public_first`.
    pub(crate) blocked: bool,
    /// For a blocked head, the receipt of its direct predecessor.
    pub(crate) retained_receipt_id: Option<String>,
}

type HandbackRepairPreRows = (
    [u8; 32],
    Option<crate::import::broken_drive_repair::layer::ComponentPreRows>,
);

/// What a hand-back plan rests on (DESIGN-PUBLICATION-GATE 1.2,
/// items 1 to 5), read in one read transaction so the values belong to one
/// snapshot of the store. The Hub's own stored rows belong to the separate
/// BUILD seam snapshot and can advance during an open window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlanBasis {
    /// Item 1: the vehicle's kept record.
    pub(crate) kept: Option<PhysicalV3Kept>,
    /// Item 2: the vehicle's import publication intent, whether any
    /// publication of the vehicle is pending, and the import revision.
    pub(crate) import_intent: Option<ImportPublicationIntent>,
    pub(crate) import_publication_pending: bool,
    pub(crate) import_revision: Option<PhysicalV3ImportRevision>,
    /// Item 3: a coverage handback this process failed to write, and the
    /// vehicle's closed-coverage digest.
    pub(crate) coverage_unreconciled: bool,
    pub(crate) closed_coverage_digest: String,
    /// Item 4: the head the candidate replaces (`None`: the vehicle has
    /// none), whether the vehicle is active and its projection binding
    /// (`None` when it has no readable one).
    pub(crate) head: Option<PlanBasisHead>,
    pub(crate) vehicle_active: bool,
    pub(crate) binding: Option<ProjectionBinding>,
    pub(crate) seam_present: bool,
    pub(crate) repair_layer: Option<String>,
    pub(crate) repair_pre_rows: Vec<HandbackRepairPreRows>,
}

impl HubStore {
    /// The [`PlanBasis`] of one vehicle, read in one DEFERRED read
    /// transaction. It reads no pack file.
    pub(crate) fn plan_basis(&self, vehicle_id: Uuid) -> Result<PlanBasis, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let vehicle = vehicle_id.to_string();
        let kept = metadata_value_in(&transaction, &physical_v3_kept_key(vehicle_id))?
            .map(|value| {
                serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
            })
            .transpose()?;
        let import_intent = metadata_value_in(&transaction, &import_publication_intent_key(vehicle_id))?
            .map(|value| {
                serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
            })
            .transpose()?;
        let import_publication_pending =
            import_publication_holds_in(&transaction)?.pending(vehicle_id);
        let import_revision = physical_v3_import_revision_in(&transaction, vehicle_id)?;
        let coverage_unreconciled = coverage_unreconciled_in(&transaction, &self.database_path)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        let closed_coverage_digest = closed_coverage_digest_for_vehicle(&transaction, &vehicle)
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        let row: Option<(String, i64, String, String)> = transaction
            .query_row(
                "SELECT snapshot_id, head_sequence, receipt_id, serve_state
                   FROM pending_physical_v3_admissions WHERE vehicle_id = ?1",
                params![vehicle.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let head = match row {
            None => None,
            Some((snapshot_id, head_sequence, receipt_id, serve_state)) => {
                let blocked = match serve_state.as_str() {
                    "public_first" => false,
                    "blocked_rotation" => true,
                    _ => return Err(StoreError::PhysicalV3AdmissionConflict),
                };
                let retained_receipt_id: Option<String> = if blocked {
                    transaction
                        .query_row(
                            "SELECT receipt_id FROM retained_physical_v3_admissions
                              WHERE vehicle_id = ?1 AND head_sequence < ?2
                              ORDER BY head_sequence DESC LIMIT 1",
                            params![vehicle.as_str(), head_sequence],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(StoreError::Query)?
                } else {
                    None
                };
                Some(PlanBasisHead {
                    snapshot_id: snapshot_id
                        .parse()
                        .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?,
                    head_sequence: u64::try_from(head_sequence)
                        .map_err(|_| StoreError::InvalidStoredSequence)?,
                    receipt_id,
                    blocked,
                    retained_receipt_id,
                })
            }
        };
        let vehicle_active: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM vehicles
                                WHERE vehicle_id = ?1 AND retired_at_ms IS NULL)",
                params![vehicle.as_str()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        let binding = Self::physical_projection_binding_in(&transaction, vehicle_id).ok();
        let seam_present = import_seam_present_in_connection(&transaction, &vehicle)?;
        let repair_layer = drive_repair_layer_in(&transaction, vehicle_id)?;
        let repair_pre_rows = active_drive_repair_keys_in(&transaction, &vehicle)?
            .into_iter()
            .map(|key| {
                let before: Option<String> = transaction.query_row(
                    "SELECT before_json FROM drive_repair_changes WHERE vehicle_id = ?1 AND component_key = ?2",
                    params![vehicle, key.as_slice()],
                    |row| row.get(0),
                ).map_err(StoreError::Query)?;
                let before = before.map(|value| serde_json::from_str(&value))
                    .transpose().map_err(|_| StoreError::DriveRepairRecord("repair pre-rows"))?;
                Ok((key, before))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;

        Ok(PlanBasis {
            kept,
            import_intent,
            import_publication_pending,
            import_revision,
            coverage_unreconciled,
            closed_coverage_digest,
            head,
            vehicle_active,
            binding,
            seam_present,
            repair_layer,
            repair_pre_rows,
        })
    }
}

#[cfg(test)]
type PhysicalAdmissionReadHook = Box<dyn FnOnce()>;

#[cfg(test)]
thread_local! {
    pub(crate) static ROTATE_DURING_PHYSICAL_ADMISSION_READ:
        std::cell::Cell<Option<PhysicalAdmissionReadHook>> = const { std::cell::Cell::new(None) };
    /// Runs between the digest's head lookup and the head load of
    /// `pending_physical_v3_pack_for_digest` (issue #98 review finding 4).
    pub(crate) static ROTATE_DURING_PHYSICAL_PACK_LOOKUP:
        std::cell::Cell<Option<PhysicalAdmissionReadHook>> = const { std::cell::Cell::new(None) };
}

impl HubStore {
    pub(crate) fn physical_v3_delta_receipt_for_base_at(
        &self,
        vehicle_id: Uuid,
        base_receipt_id: &str,
        target_receipt_id: &str,
        now_ms: i64,
    ) -> Result<Option<(String, String, Vec<u8>)>, StoreError> {
        let row: Option<(String, String, Vec<u8>, String)> = self
            .open_read_only_connection()?
            .query_row(
                "SELECT delta.base_manifest_signed_sha256,
                        delta.target_manifest_signed_sha256,delta.receipt_json,target.snapshot_id
                   FROM physical_v3_delta_transitions AS delta
                   JOIN pending_physical_v3_admissions AS target
                     ON target.receipt_id=delta.target_receipt_id
                   JOIN retained_physical_v3_admissions AS base
                     ON base.receipt_id=delta.base_receipt_id
                  WHERE delta.vehicle_id=?1 AND delta.base_receipt_id=?2
                    AND delta.target_receipt_id=?3
                    AND target.vehicle_id=?1 AND target.serve_state='public_first'
                    AND base.vehicle_id=?1 AND base.expires_at_ms>?4
                    AND base.head_sequence+1=target.head_sequence",
                params![vehicle_id.to_string(),base_receipt_id,target_receipt_id,now_ms],
                |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((base_sha, target_sha, receipt, target_snapshot)) = row else {
            return Ok(None);
        };
        let target_snapshot = target_snapshot
            .parse::<Uuid>()
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        if !self.physical_v3_admission_served(vehicle_id, target_snapshot)? {
            return Ok(None);
        }
        Ok(Some((base_sha, target_sha, receipt)))
    }

    /// The delta pack a digest names, served only to a scope that can see the
    /// vehicle the transition belongs to; the owner predicate sits before the
    /// LIMIT, so an ungranted digest is `Ok(None)`, as for an unknown one. A
    /// target head of another generation than its source's current one names
    /// no servable delta (issue #98 review).
    pub(crate) fn physical_v3_delta_pack_for_digest_at(
        &self,
        digest: Sha256Digest,
        now_ms: i64,
        scope: VehicleScope,
    ) -> Result<Option<StoredPack>, StoreError> {
        let row: Option<(String, i64, String, String)> = self
            .open_read_only_connection()?
            .query_row(
                "SELECT packs.relative_path,packs.compressed_bytes,delta.vehicle_id,target.snapshot_id
                   FROM physical_v3_delta_packs AS packs
                   JOIN physical_v3_delta_transitions AS delta
                     ON delta.target_receipt_id=packs.target_receipt_id
                   JOIN pending_physical_v3_admissions AS target
                     ON target.receipt_id=delta.target_receipt_id
                   JOIN retained_physical_v3_admissions AS base
                     ON base.receipt_id=delta.base_receipt_id
                  WHERE packs.sha256=?1 AND target.serve_state='public_first'
                    AND base.expires_at_ms>?2
                    AND json_extract(CAST(target.manifest_json AS TEXT),'$.generation')
                        =(SELECT source.generation FROM vehicles AS vehicle
                            JOIN sources AS source ON source.source_id=vehicle.source_id
                           WHERE vehicle.vehicle_id=delta.vehicle_id)
                    AND (?3 IS NULL OR EXISTS (SELECT 1 FROM device_vehicle_grants AS grants
                                                WHERE grants.device_id=?3
                                                  AND grants.vehicle_id=delta.vehicle_id))
                  LIMIT 1",
                params![digest.to_string(), now_ms, scope.grant_device_param()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((relative_path, bytes, vehicle_id, target_snapshot)) = row else {
            return Ok(None);
        };
        let (Ok(vehicle_id), Ok(target_snapshot)) =
            (vehicle_id.parse::<Uuid>(), target_snapshot.parse::<Uuid>())
        else {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        };
        if !self.physical_v3_admission_served(vehicle_id, target_snapshot)? {
            return Ok(None);
        }
        if relative_path != format!("/v1/packs/sha256/{digest}.sqlite.zst")
            || !(1..=16_777_216).contains(&bytes)
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        Ok(Some(StoredPack {
            digest,
            compressed_bytes: bytes as u64,
            path: self.packs_dir.join("sha256").join(format!("{digest}.sqlite.zst")),
        }))
    }
}

/// The `hub_metadata` key of a vehicle's physical heads planned with the
/// import seam (M03-T21).
fn physical_v3_seam_planned_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_seam_planned:{vehicle_id}")
}

/// The `hub_metadata` key of the coverage digests the vehicle's planned
/// physical heads were planned with (M03-T22).
fn physical_v3_seam_coverage_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_seam_coverage:{vehicle_id}")
}

/// The directory under the packs directory that holds the kept archives
/// (the importer's `PHYSICAL_KEPT_DIRECTORY`).
pub(crate) const PHYSICAL_V3_KEPT_DIRECTORY: &str = "physical-kept";

/// One file a kept-archive record names (DEC-250): its name in the kept
/// directory, its recorded size when the record has one (the archive; the
/// source sessions record only a digest) and its SHA-256 as lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PhysicalV3KeptFile {
    pub(crate) name: String,
    pub(crate) bytes: Option<u64>,
    pub(crate) sha256: String,
}

/// Every file the kept-archive records of `connection`'s catalogue name, in
/// name order: per record with an archive, `<vehicle>.<generation>.kept` and
/// `<vehicle>.<generation>.source.json`. Records without an archive (legacy
/// raw bases) name nothing here; a new backup refuses them first
/// (`require_no_legacy_kept_base_in`), a restored older one keeps its record. A record that does not read
/// back, or whose digest is not canonical SHA-256 hex, is refused.
pub(crate) fn physical_v3_kept_files_in(
    connection: &Connection,
) -> Result<Vec<PhysicalV3KeptFile>, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT key, value FROM hub_metadata WHERE key LIKE 'physical_v3_kept:%' ORDER BY key",
        )
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    let canonical = |digest: &str| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    };
    let mut files = Vec::new();
    for (key, value) in rows {
        let vehicle_id = key
            .strip_prefix("physical_v3_kept:")
            .and_then(|id| id.parse::<Uuid>().ok())
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let kept: PhysicalV3Kept =
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        let Some(archive) = kept.archive else {
            continue;
        };
        if !canonical(&archive.digest) || !canonical(&kept.source) {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        files.push(PhysicalV3KeptFile {
            name: format!("{vehicle_id}.{}.kept", archive.generation),
            bytes: Some(archive.bytes),
            sha256: archive.digest,
        });
        files.push(PhysicalV3KeptFile {
            name: format!("{vehicle_id}.{}.source.json", archive.generation),
            bytes: None,
            sha256: kept.source,
        });
    }
    files.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(files)
}

/// The kept-base ownership records of a catalogue, validated for reclamation
/// (DEC-250). `records` holds, per vehicle key, the record when it reads back
/// with canonical digests and `None` when it does not; `unattributable` is set
/// when a key names no vehicle, so no kept file can be attributed safely.
#[derive(Debug, Default)]
pub(crate) struct PhysicalV3KeptReferences {
    pub(crate) records: std::collections::HashMap<Uuid, Option<PhysicalV3Kept>>,
    pub(crate) unattributable: bool,
}

/// Reads every `physical_v3_kept:*` record without guessing: a damaged record
/// is kept as `None` for its vehicle, an unparsable key marks the set
/// unattributable.
pub(crate) fn physical_v3_kept_references_in(
    connection: &Connection,
) -> Result<PhysicalV3KeptReferences, StoreError> {
    let rows = connection
        .prepare("SELECT key, value FROM hub_metadata WHERE key LIKE 'physical_v3_kept:%'")
        .map_err(StoreError::Query)?
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    let canonical = |digest: &str| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    };
    let mut references = PhysicalV3KeptReferences::default();
    for (key, value) in rows {
        let Some(vehicle_id) = key
            .strip_prefix("physical_v3_kept:")
            .filter(|id| id.len() == 36)
            .and_then(|id| id.parse::<Uuid>().ok())
        else {
            references.unattributable = true;
            continue;
        };
        let record = serde_json::from_str::<PhysicalV3Kept>(&value).ok().filter(|kept| {
            canonical(&kept.stage)
                && canonical(&kept.source)
                && kept.archive.as_ref().is_none_or(|archive| canonical(&archive.digest))
                // An unrecognised archive field must not masquerade as a
                // legacy record, even if a legacy pair still exists.
                && (kept.archive.is_some()
                    || serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&value)
                        .is_ok_and(|fields| {
                            fields.keys().all(|key| matches!(key.as_str(), "stage" | "source" | "archive"))
                        }))
        });
        if key != format!("physical_v3_kept:{vehicle_id}") {
            // Another spelling of a UUID names the same vehicle as the
            // canonical key, so ownership is ambiguous whichever row comes
            // first: refuse that vehicle and hold every kept file.
            references.unattributable = true;
            references.records.insert(vehicle_id, None);
            continue;
        }
        // A refusal recorded by a colliding spelling is never overwritten.
        references.records.entry(vehicle_id).or_insert(record);
    }
    Ok(references)
}

/// Refuses a new backup while any kept record of `connection`'s catalogue is
/// a legacy raw base (no archive). That base is two files (the raw stage and
/// its source sessions) whose recorded digest is the stage's logical one, so
/// a backup cannot authenticate them as members; carrying a backup without
/// them would silently lose the vehicle's replay base. Restoring an older
/// backup that holds such a record is unaffected.
pub(crate) fn require_no_legacy_kept_base_in(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT key, value FROM hub_metadata WHERE key LIKE 'physical_v3_kept:%' ORDER BY key",
        )
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    for (key, value) in rows {
        let vehicle_id = key
            .strip_prefix("physical_v3_kept:")
            .and_then(|id| id.parse::<Uuid>().ok())
            .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
        let kept: PhysicalV3Kept =
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        if kept.archive.is_none() {
            return Err(StoreError::BackupLegacyKeptBase(vehicle_id));
        }
    }
    Ok(())
}

/// The `hub_metadata` key of the stage and source kept for the vehicle's
/// handback (M03-T22).
fn physical_v3_kept_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_kept:{vehicle_id}")
}

fn physical_v3_handback_plan_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_handback_plan:{vehicle_id}")
}

const HANDBACK_CANDIDATE_PREFIX: &str = "physical_v3_handback_candidate:";
const HANDBACK_CANDIDATE_KEYS: &str = "physical_v3_handback_candidate:*";

/// An unpublished handback's file reservations, relative to the packs root.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct HandbackCandidate {
    pub(crate) run_id: Uuid,
    pub(crate) started_at_ms: i64,
    pub(crate) files: Vec<PathBuf>,
}

impl HandbackCandidate {
    fn validate(&self) -> Result<(), StoreError> {
        for path in &self.files {
            let name = path
                .to_str()
                .ok_or(StoreError::PhysicalV3AdmissionConflict)?;
            let parts: Vec<_> = name.split('/').collect();
            let owned_shape = match parts.as_slice() {
                [file] | ["sha256", file] => file
                    .strip_suffix(".sqlite.zst")
                    .is_some_and(is_pack_object_name),
                [".staging", _] => true,
                ["physical-kept", file] => kept_shape(file, false).is_some(),
                ["physical-kept", ".staging", file] => {
                    kept_shape(sqlite_base_name(file), true).is_some()
                }
                ["import-publication", file] => capture_file_owner(file).is_some(),
                ["import-publication", ".staging", file] => {
                    kept_shape(sqlite_base_name(file), true).is_some()
                }
                _ => false,
            };
            let plain = parts
                .iter()
                .all(|part| !matches!(*part, "" | "." | "..") && !part.contains('\0'));
            if !plain || !owned_shape {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
        }
        Ok(())
    }
}

/// None means a marker this build cannot interpret. Cleanup callers must
/// preserve files until the holder of the run lock clears the dead markers.
fn handback_candidate_files_in(
    connection: &Connection,
) -> Result<Option<HashSet<PathBuf>>, StoreError> {
    let mut statement = connection
        .prepare("SELECT value FROM hub_metadata WHERE key GLOB ?1")
        .map_err(StoreError::Query)?;
    let mut rows = statement
        .query([HANDBACK_CANDIDATE_KEYS])
        .map_err(StoreError::Query)?;
    let mut files = HashSet::new();
    while let Some(row) = rows.next().map_err(StoreError::Query)? {
        let candidate = row.get_ref(0).map_err(StoreError::Query)?.as_str().ok()
            .and_then(|value| serde_json::from_str::<HandbackCandidate>(value).ok());
        let Some(candidate) = candidate.filter(|candidate| candidate.validate().is_ok()) else {
            return Ok(None);
        };
        files.extend(candidate.files);
    }
    Ok(Some(files))
}

/// The inputs a vehicle's planned physical head was a function of
/// (M08-T19): a handback whose inputs have the same digest plans the same
/// head, so it serves `snapshot_id` again under the new coverage.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PhysicalV3HandbackPlan {
    pub(crate) snapshot_id: String,
    /// The instants the kept stage's source children span, inclusive.
    pub(crate) span: Option<(i64, i64)>,
    pub(crate) inputs: String,
    /// Whether the optional prepared month was made for this head with
    /// these inputs. Without it the early answer serves the head and runs
    /// the preparation alone (M08-T19).
    #[serde(default)]
    pub(crate) prepared: bool,
}

/// What is kept for a vehicle's handback (M03-T22): the logical digest of
/// the physical stage and the digest of the import's source sessions. With
/// `archive` the base is one compact kept archive and its generation's
/// source file (DEC-250); without it, a record an earlier build wrote, the
/// legacy raw stage and source file, readable until a verified conversion
/// replaces the record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PhysicalV3Kept {
    pub(crate) stage: String,
    pub(crate) source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) archive: Option<PhysicalV3KeptArchive>,
}

/// The kept archive of a vehicle's replay base (DEC-250): its files are
/// `<vehicle>.<generation>.kept` and `<vehicle>.<generation>.source.json`
/// in the kept directory.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PhysicalV3KeptArchive {
    pub(crate) generation: Uuid,
    pub(crate) format: u32,
    /// SHA-256 of the whole archive file.
    pub(crate) digest: String,
    pub(crate) bytes: u64,
    pub(crate) decoded_bytes: u64,
}

/// The coverage digest each planned head was planned with; none recorded is
/// an empty map (M03-T22).
fn physical_v3_seam_coverage_in_connection(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<std::collections::BTreeMap<String, String>, StoreError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM hub_metadata WHERE key = ?1",
            params![physical_v3_seam_coverage_key(vehicle_id)],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)?;
    match value {
        Some(value) => {
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
        }
        None => Ok(std::collections::BTreeMap::new()),
    }
}

/// The snapshot ids of the vehicle's physical heads planned with the import
/// seam; none recorded is an empty set.
fn physical_v3_seam_planned_in_connection(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<std::collections::BTreeSet<String>, StoreError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM hub_metadata WHERE key = ?1",
            params![physical_v3_seam_planned_key(vehicle_id)],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)?;
    match value {
        Some(value) => {
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
        }
        None => Ok(std::collections::BTreeSet::new()),
    }
}

fn insert_retained_physical_v3_admission(
    transaction: &Transaction<'_>,
    admission: &PendingPhysicalV3Admission,
    retained_at_ms: i64,
    expires_at_ms: i64,
) -> Result<(), StoreError> {
    let manifest_json =
        serde_json::to_vec(&admission.manifest).map_err(StoreError::SerializeManifest)?;
    transaction
        .execute(
            "INSERT INTO retained_physical_v3_admissions(
                vehicle_id, snapshot_id, installation_id, account_id,
                generation, selected_car_id, profile, head_sequence,
                chunk_count, manifest_sha256, ordered_chunks_sha256,
                receipt_id, retained_at_ms, expires_at_ms, manifest_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                admission.vehicle_id.to_string(),
                admission.snapshot_id.to_string(),
                admission.installation_id.to_string(),
                admission.account_id.to_string(),
                i64::try_from(admission.manifest.generation)
                    .map_err(|_| StoreError::SequenceTooLarge)?,
                admission.selected_car_id,
                HUB_SYNC_V1_1_3_PROFILE,
                i64::try_from(admission.head_sequence)
                    .map_err(|_| StoreError::SequenceTooLarge)?,
                i64::from(admission.chunk_count),
                admission.manifest_sha256.to_string(),
                admission.ordered_chunks_sha256.to_string(),
                admission.receipt_id.as_str(),
                retained_at_ms,
                expires_at_ms,
                manifest_json,
            ],
        )
        .map_err(StoreError::PublishManifest)?;
    for pack in &admission.manifest.chunks {
        transaction
            .execute(
                "INSERT INTO retained_physical_v3_packs(
                    receipt_id, ordinal, sha256, relative_path,
                    compressed_bytes, uncompressed_bytes
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    admission.receipt_id.as_str(),
                    i64::from(pack.ordinal),
                    pack.sha256.to_string(),
                    pack.relative_path,
                    i64::try_from(pack.compressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                    i64::try_from(pack.uncompressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                ],
            )
            .map_err(StoreError::PublishManifest)?;
    }
    Ok(())
}

pub(crate) fn physical_v3_admission_is_public(admission: &PendingPhysicalV3Admission) -> bool {
    (1..=9_007_199_254_740_991).contains(&admission.head_sequence)
        && (1..=1_771).contains(&admission.manifest.chunks.len())
        && admission
            .manifest
            .chunks
            .iter()
            .all(|pack| (1..=16 * 1024 * 1024).contains(&pack.compressed_bytes))
}

pub(crate) fn physical_v3_admission_from_manifest(
    manifest: &SyncManifest,
    selected_car_id: i64,
) -> Result<PendingPhysicalV3Admission, StoreError> {
    if i16::try_from(selected_car_id).is_err() {
        return Err(StoreError::PhysicalV3AdmissionInvalid);
    }
    let manifest_json = serde_json::to_vec(manifest).map_err(StoreError::SerializeManifest)?;
    let manifest_sha256 = Sha256Digest::of_bytes(&manifest_json);
    let mut chunks = Sha256::new();
    chunks.update(b"teslatlas-hub/hub-sync-v1/1.3.0/physical-chunks/v1\0"); // rename:keep
    chunks.update(
        u32::try_from(manifest.chunks.len())
            .map_err(|_| StoreError::PhysicalV3AdmissionInvalid)?
            .to_be_bytes(),
    );
    for pack in &manifest.chunks {
        chunks.update(pack.ordinal.to_be_bytes());
        chunks.update(pack.sha256.as_bytes());
    }
    let ordered_chunks_sha256 = Sha256Digest::from_bytes(chunks.finalize().into());
    let mut receipt = Sha256::new();
    receipt.update(b"teslatlas-hub/hub-sync-v1/1.3.0/physical-receipt/v1\0"); // rename:keep
    receipt.update(manifest.installation_id.as_bytes());
    receipt.update(manifest.account_id.as_bytes());
    receipt.update(manifest.vehicle_id.as_bytes());
    receipt.update(selected_car_id.to_be_bytes());
    receipt.update(manifest.snapshot_id.as_bytes());
    receipt.update(manifest.head_sequence.to_be_bytes());
    receipt.update(manifest_sha256.as_bytes());
    receipt.update(ordered_chunks_sha256.as_bytes());
    let receipt_id = format!("{PHYSICAL_V3_RECEIPT_PREFIX}{}", hex::encode(receipt.finalize()));
    Ok(PendingPhysicalV3Admission {
        installation_id: manifest.installation_id,
        account_id: manifest.account_id,
        vehicle_id: manifest.vehicle_id,
        selected_car_id,
        snapshot_id: manifest.snapshot_id,
        head_sequence: manifest.head_sequence,
        chunk_count: manifest.chunk_count,
        manifest_sha256,
        ordered_chunks_sha256,
        receipt_id,
        manifest: manifest.clone(),
    })
}

fn validate_pending_physical_v3_manifest(manifest: &SyncManifest) -> Result<(), StoreError> {
    if manifest.schema != HUB_PROJECTION_SCHEMA_V3
        || manifest.mode != crate::protocol::TransferMode::FullSnapshot
    {
        return Err(StoreError::PhysicalV3AdmissionInvalid);
    }
    manifest
        .validate_with_limits(ProtocolLimits::hub_sync_v1_1_3_schema_2_2())
        .map_err(StoreError::Manifest)
}


/// What the catalogue holds for a vehicle's physical head.
#[derive(Debug, Clone)]
pub(crate) enum ServedHeadState {
    /// The vehicle has no physical head.
    Absent,
    /// It has one that is not public or may not be served now.
    Withheld,
    Served(std::sync::Arc<ServedPhysicalHead>),
}

/// One chunk of a served physical head.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ServedHeadChunk {
    pub(crate) ordinal: u32,
    pub(crate) digest: Sha256Digest,
    pub(crate) compressed_bytes: u64,
}

/// A vehicle's physical head as the pack routes need it: which packs belong to
/// it and how large they are, in chunk order.
#[derive(Debug)]
pub(crate) struct ServedPhysicalHead {
    pub(crate) snapshot_id: Uuid,
    pub(crate) chunks: Vec<ServedHeadChunk>,
    by_digest: HashMap<Sha256Digest, usize>,
}

impl ServedPhysicalHead {
    fn from_admission(admission: &PendingPhysicalV3Admission) -> Self {
        let mut chunks = admission
            .manifest
            .chunks
            .iter()
            .map(|pack| ServedHeadChunk {
                ordinal: pack.ordinal,
                digest: pack.sha256,
                compressed_bytes: pack.compressed_bytes,
            })
            .collect::<Vec<_>>();
        chunks.sort_by_key(|chunk| chunk.ordinal);
        let by_digest = chunks
            .iter()
            .enumerate()
            .map(|(position, chunk)| (chunk.digest, position))
            .collect();
        Self {
            snapshot_id: admission.snapshot_id,
            chunks,
            by_digest,
        }
    }

    pub(crate) fn chunk(&self, digest: Sha256Digest) -> Option<&ServedHeadChunk> {
        self.by_digest.get(&digest).map(|position| &self.chunks[*position])
    }
}

/// How long a loaded head is reused at most, whatever the catalogue does. The
/// catalogue's own changes are seen at once (see [`ServedHeadCache`]); this
/// bounds what is not in it, such as the import coverage store beside it.
const SERVED_HEAD_MAX_AGE: Duration = Duration::from_secs(2);

/// The served physical heads this process has loaded, reused while the
/// catalogue is unchanged.
///
/// Loading a head parses and verifies its whole manifest and stats every pack
/// file, which costs tens of milliseconds for a long history and was paid by
/// every pack request. A held read connection reports SQLite's
/// `data_version`, which moves whenever any other connection commits to the
/// catalogue, so a rotation, a retirement, a grant change or a generation move
/// is seen by the next request, exactly as when each request loaded its own.
#[derive(Default)]
pub(crate) struct ServedHeadCache {
    state: std::sync::Mutex<ServedHeadCacheState>,
}

#[derive(Default)]
struct ServedHeadCacheState {
    watcher: Option<Connection>,
    heads: HashMap<Uuid, CachedServedHead>,
}

struct CachedServedHead {
    data_version: i64,
    loaded_at: Instant,
    head: ServedHeadState,
}

impl ServedHeadCache {
    /// The vehicle's served head, loaded at most once per catalogue state. A
    /// load that fails is not remembered.
    pub(crate) fn served_head(
        &self,
        store: &HubStore,
        vehicle_id: Uuid,
    ) -> Result<ServedHeadState, StoreError> {
        // Held across the load, so concurrent requests for one head wait for one
        // load instead of making their own.
        let mut state = self
            .state
            .lock()
            .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
        if state.watcher.is_none() {
            state.watcher = Some(store.open_read_only_connection()?);
        }
        // Read before the load: a commit that lands during it is then seen as a
        // change by the next call.
        let data_version: i64 = state
            .watcher
            .as_ref()
            .expect("watcher was just opened")
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .map_err(StoreError::Query)?;
        if let Some(cached) = state.heads.get(&vehicle_id)
            && cached.data_version == data_version
            && cached.loaded_at.elapsed() < SERVED_HEAD_MAX_AGE
        {
            return Ok(cached.head.clone());
        }
        let head = store.load_served_physical_v3_head(vehicle_id)?;
        state.heads.insert(
            vehicle_id,
            CachedServedHead {
                data_version,
                loaded_at: Instant::now(),
                head: head.clone(),
            },
        );
        Ok(head)
    }
}

include!("recorder_history.rs");
