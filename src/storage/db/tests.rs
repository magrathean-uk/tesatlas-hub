// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use crate::hub_pack::ProjectionSnapshot;
use crate::protocol::{
    CursorClaims, CursorKey, HUB_PROJECTION_SCHEMA_V3, LINEAGE_PROTOCOL_V2, LineageBase,
    LineageCapability, LineageDelta, LineageManifestV2, MirrorTable, OpaqueCursor, PackCompression,
    PackFormat, ProtocolError, ProtocolVersion, SchemaVersion, SequenceRange, TransferMode,
};

use crate::test_assertions::LabelledResult;

/// The shared fallible store constructor for synthetic fixtures.
fn try_test_store() -> Result<(tempfile::TempDir, HubStore), Box<dyn std::error::Error>> {
    let temporary = crate::private_tempdir()?;
    let store = HubStore::initialize(temporary.path())?;
    Ok((temporary, store))
}

include!("tests/database_and_migrations.rs");
include!("tests/catalogue_and_pairing.rs");
include!("tests/device_vehicle_grants.rs");
include!("tests/device_credentials.rs");
include!("tests/observations_and_import_setup.rs");
include!("tests/projection_state.rs");
include!("tests/sparse_successors.rs");
include!("tests/live_sync.rs");
include!("tests/import_generation.rs");
include!("tests/schema22_and_lifecycle.rs");
include!("tests/lifecycle_integration.rs");
include!("tests/drive_lifecycle.rs");
include!("tests/close_paging.rs");
include!("tests/charge_lifecycle.rs");
include!("tests/cost_close.rs");
include!("tests/imported_retirement.rs");
include!("tests/seed_noop.rs");
include!("tests/cost_fill.rs");
include!("tests/efficiency.rs");
include!("tests/public_history_queries.rs");
include!("tests/drive_route_positions.rs");
include!("tests/address_lookup_cache.rs");
include!("tests/terrain_tile_digests.rs");
include!("tests/lineage_digest_cache.rs");
include!("tests/collector_state.rs");
include!("tests/receiver_and_retirement.rs");
include!("tests/auth_state.rs");
include!("tests/legacy_attempt_close.rs");
include!("tests/credential_rejection_store.rs");

#[path = "tests/charge_dip_top_up.rs"]
mod charge_dip_top_up;
#[path = "tests/inherited_drives.rs"]
mod inherited_drives;
#[path = "tests/updates_watermark_seed.rs"]
mod updates_watermark_seed;
#[path = "tests/counter_restart_fee.rs"]
mod counter_restart_fee;
#[path = "tests/dc_session_brands.rs"]
mod dc_session_brands;
#[path = "tests/import_watermarks_and_charge_kind.rs"]
mod import_watermarks_and_charge_kind;
#[path = "tests/vehicle_identity.rs"]
mod vehicle_identity;
#[path = "tests/vehicle_identity_tidy.rs"]
mod vehicle_identity_tidy;
#[path = "tests/geofence_relabel.rs"]
mod geofence_relabel;
#[path = "tests/geofence_validation.rs"]
mod geofence_validation;
#[path = "tests/geofence_save_and_import.rs"]
mod geofence_save_and_import;
#[path = "tests/terrain_commits.rs"]
mod terrain_commits;
#[path = "tests/terrain_recompute.rs"]
mod terrain_recompute;
#[path = "tests/terrain_seeds_and_restarts.rs"]
mod terrain_seeds_and_restarts;
#[path = "tests/terrain_queue.rs"]
mod terrain_queue;

#[path = "tests/schema_floor.rs"]
pub(super) mod schema_floor;

#[path = "tests/import_seam_schema.rs"]
mod import_seam_schema;
#[path = "tests/import_seam_hub_ids.rs"]
mod import_seam_hub_ids;
#[path = "tests/consistent_handback_reads.rs"]
mod consistent_handback_reads;
#[path = "tests/seam_repair_store.rs"]
mod seam_repair_store;
#[path = "tests/seam_repair_handback.rs"]
mod seam_repair_handback;

#[path = "tests/source_key_guards.rs"]
mod source_key_guards;

#[path = "tests/import_storage_cost.rs"]
mod import_storage_cost;

#[path = "tests/catalogue_maintenance.rs"]
mod catalogue_maintenance;

#[path = "tests/pack_offers.rs"]
mod pack_offers;
#[path = "tests/frozen_base.rs"]
mod frozen_base;

#[path = "tests/drive_repair.rs"]
mod drive_repair;
#[path = "tests/upgrade_start_checks.rs"]
mod upgrade_start_checks;
#[path = "tests/stored_route_check.rs"]
mod stored_route_check;
