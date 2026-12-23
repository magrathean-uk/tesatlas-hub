// SPDX-License-Identifier: AGPL-3.0-only

//! Source database compatibility, capture, and projection.

pub(crate) mod canonical_json;
pub mod direct;
pub mod fragments;
pub mod importer;
pub mod parity;
pub mod progress;
pub mod projection;
pub mod projection_state;
pub mod reader;
pub mod schema;
pub mod seam;
pub mod source;
pub mod stage;

// The store still names the changed-set writer through this module.
pub(crate) use crate::sync::physical_delta_pack;
