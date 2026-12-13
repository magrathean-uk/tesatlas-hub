// SPDX-License-Identifier: AGPL-3.0-only

//! The live overlay's store and journal (hub-sync-v1 1.5, "live overlay").
//!
//! Part 1: data structures and the changed-set builder; no route serves them
//! yet. Live drives, charges, states, updates and car edits arrive as the
//! read model's `SyncMutation`s, are converted once into exact physical rows
//! and kept in a small store beside the head. Each publication is one
//! `teslatlas-physical-v3-delta-v1` changed set bound to the current head
//! and advancing `live_sequence` by one. Cost is the size of the change, never
//! the size of the history, and no head pack is rewritten.
//!
//! * `row`: typed physical values, the 1.4 pack schema and the row digest.
//! * `convert`: the recorder's exact rows of a session (written and read
//!   back with a full pack's schema and inserts), and, where no exact row is
//!   given, lineage JSON rows to physical rows (ids, address and geofence
//!   spaces, stationary positions for charges).
//! * `store`: the row store, the second mutation cursor, the head ledger and
//!   the journal with its fold bound.
//! * `step`: the directed changed-set builder and its pack and receipt writer.
//!
//! Live changes that cannot be expressed as an upsert of a live root (a
//! tombstone, an edit of a root that exists only in the head packs, a root
//! whose closure alone exceeds the 1.4 limits, a journal past its bound) are
//! never guessed at: they answer `NeedsRotation` and the caller folds the live
//! rows into a new head.

#![allow(dead_code)] // The serving route (part 2) is the first non-test caller.

mod convert;
mod row;
mod step;
mod store;

#[cfg(test)]
pub(crate) mod tests;

#[allow(unused_imports)]
pub(crate) use convert::{SYNTH_POSITION_ID_BASE, exact_session_rows};
#[allow(unused_imports)]
pub(crate) use row::{LiveRow, LiveValue, table_schema};
#[allow(unused_imports)]
pub(crate) use step::{LiveStepLimits, PrepareOutcome, PreparedLiveStep, StepContext};
#[allow(unused_imports)]
#[cfg(test)]
pub(crate) use store::head_table_rows;
#[allow(unused_imports)]
pub(crate) use store::{
    ApplyOutcome, ExactRows, FoldBound, FoldReason, HeadSeed, JournalEntry, LiveHeadIdentity, LiveHeadState,
    LiveStore, LiveStoreError, PendingRotation, PendingSummary, RotationReason, RotationRoot, exact_rows_by_key,
};
