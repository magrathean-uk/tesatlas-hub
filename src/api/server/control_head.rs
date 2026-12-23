// SPDX-License-Identifier: AGPL-3.0-only

//! The served physical head as the `changes-since` route needs it.
//!
//! A live App asks after every wake of its wait, and most answers are one small
//! step or nothing. Loading the head parses and hashes its whole manifest and
//! looks at every pack file, and its signed manifest is built only to learn its
//! digest. All of that is the same until the head changes, so it is kept, and
//! each request makes the cheap check that the head it names is still served.

use super::*;
use crate::{
    db::{PendingPhysicalV3Admission, StoreError},
    runtime::live_overlay::{OverlayError, head_identity},
    sync::physical_live::LiveHeadIdentity,
};
use std::sync::{OnceLock, PoisonError};

/// How long a loaded head is kept at most. The per-request check covers all the
/// catalogue decides; this bounds how long a missing pack file goes unseen.
const CONTROL_HEAD_MAX_AGE: Duration = Duration::from_secs(60);

/// A public physical head, with the digests of its signed manifests once a
/// request has asked for them.
pub(super) struct ControlHead {
    pub(super) admission: PendingPhysicalV3Admission,
    loaded_at: Instant,
    manifest_sha256: OnceLock<String>,
    live_identity: OnceLock<LiveHeadIdentity>,
}

impl ControlHead {
    /// The digest of the head's signed hub-sync-v1@1.4.0 manifest.
    pub(super) fn manifest_sha256(
        &self,
        signing: &ManifestSigning,
    ) -> Result<&str, serde_json::Error> {
        if let Some(digest) = self.manifest_sha256.get() {
            return Ok(digest);
        }
        let document = signing.signed_physical_manifest_document(&self.admission)?;
        Ok(self
            .manifest_sha256
            .get_or_init(|| Sha256Digest::of_bytes(&document).to_string()))
    }

    /// The identity a hub-sync-v1@1.5.0 checkpoint holds for the head.
    pub(super) fn live_identity(
        &self,
        signing: &ManifestSigning,
        store: &HubStore,
    ) -> Result<&LiveHeadIdentity, OverlayError> {
        if let Some(identity) = self.live_identity.get() {
            return Ok(identity);
        }
        let identity = head_identity(signing, &self.admission, store)?;
        Ok(self.live_identity.get_or_init(|| identity))
    }
}

#[derive(Default)]
pub(super) struct ControlHeadCache {
    heads: Mutex<HashMap<Uuid, Arc<ControlHead>>>,
    /// Full loads made, for tests that prove one is not repeated.
    #[cfg(test)]
    pub(super) loads: std::sync::atomic::AtomicUsize,
}

impl ControlHeadCache {
    /// The vehicle's public head that may be served now, if it has one.
    /// Blocking. A load that fails is not remembered.
    pub(super) fn served(
        &self,
        store: &HubStore,
        vehicle_id: Uuid,
    ) -> Result<Option<Arc<ControlHead>>, StoreError> {
        // Held across the load, so concurrent requests wait for one load instead
        // of making their own.
        let mut heads = self.heads.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(head) = heads.get(&vehicle_id)
            && head.loaded_at.elapsed() < CONTROL_HEAD_MAX_AGE
            && store.physical_v3_head_still_served(&head.admission)?
        {
            return Ok(Some(Arc::clone(head)));
        }
        heads.remove(&vehicle_id);
        #[cfg(test)]
        self.loads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let Some(admission) = store
            .pending_physical_v3_control_admission_for_vehicle(vehicle_id)?
            .filter(crate::db::physical_v3_admission_is_public)
        else {
            return Ok(None);
        };
        let head = Arc::new(ControlHead {
            admission,
            loaded_at: Instant::now(),
            manifest_sha256: OnceLock::new(),
            live_identity: OnceLock::new(),
        });
        heads.insert(vehicle_id, Arc::clone(&head));
        Ok(Some(head))
    }
}
