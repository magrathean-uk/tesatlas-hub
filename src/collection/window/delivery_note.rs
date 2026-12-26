// SPDX-License-Identifier: AGPL-3.0-only

// The running service's own look for cars that cannot be fetched. A wait
// starts when it is first noticed (see `storage/db/delivery_state.rs`), and no
// publication runs when a pack is lost or a seal's publication has not started.

use super::{Inner, WindowController};

/// How often the store is looked over between seals, in monotonic seconds.
const DELIVERY_LOOK_SECONDS: u64 = 5 * 60;

impl WindowController {
    /// Whether a look is due now; if so it counts as made.
    pub(super) fn delivery_look_due(&self, inner: &mut Inner) -> bool {
        let mono = self.clock.mono();
        let due = inner
            .always_on
            .delivery_noted_mono
            .is_none_or(|noted| mono.saturating_sub(noted) >= DELIVERY_LOOK_SECONDS);
        if due {
            inner.always_on.delivery_noted_mono = Some(mono);
        }
        due
    }

    /// Runs outside the controller's lock, after any seal has committed. Never
    /// part of a seal's or a recording's result.
    pub(super) fn note_delivery(&self) {
        let (Some(dir), Some(now_ms)) = (self.data_dir(), self.clock.wall().checked_mul(1000)) else {
            return;
        };
        if !dir.join("hub.sqlite").exists() {
            return;
        }
        let noted = crate::db::HubStore::open_existing(&dir)
            .and_then(|store| store.record_delivery_marks(None, now_ms));
        if noted.is_err() {
            tracing::warn!("delivery state was not noted; the next look notes it");
        }
    }
}
