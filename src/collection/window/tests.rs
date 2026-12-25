// SPDX-License-Identifier: AGPL-3.0-only

//! Tests for the window core. `collection_window` covers grants, the issuer,
//! the gate, hard expiry and the supervisor; `window_resume` covers restart,
//! clock rollback, handback and import admission. Row-level import catch-up
//! is proven by M03-T04, not here.

mod always_on;
mod collection_window;
mod delivery_note;
mod drive_grace;
mod import_seam_coverage;
mod seam_repair_handback;
mod support;
mod takeover_abort;
mod window_resume;
