// SPDX-License-Identifier: AGPL-3.0-only

//! I11: the guard on `HISTORY_PROJECTION_REVISION`. The revision moves on
//! purpose, never with a build, so every change to a source that shapes what
//! the Hub publishes or physically captures for the same source rows must
//! record a decision in [`LEDGER`]: a bump (every Hub then rebuilds once), or
//! a reviewed reason why the published history cannot differ.
//!
//! This is also the rule for Hub store schema bumps. A migration that
//! can change captured or published history must bump
//! `HISTORY_PROJECTION_REVISION` in the same change. A reviewed
//! `NoOutputChange` migration keeps the revision and the stored basis.
//!
//! The guarded set is derived, not hand-picked: every non-test `.rs` and
//! `.sql` file under [`GUARDED_ROOTS`], less the reviewed [`EXCLUDED`]
//! entries. A new module under a root is covered on arrival. Every `crate::`
//! path those sources use, and every path into a crate of this repository
//! (workspace members and path dependencies, such as `tesatlas_compute`),
//! must resolve to a guarded source or to a reviewed [`DEPENDENCIES`] entry
//! that shapes no history, so a new dependency outside the roots fails until
//! someone classifies it.
//!
//! [`LEDGER`] is append-only and [`LEDGER_CHAIN`] freezes every recorded
//! entry, so refreshing a recorded digest in place fails.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::HISTORY_PROJECTION_REVISION;

// The frozen format identifiers whose bytes enter stored digests. Spelled in
// parts so this guard does not count as a new user of the frozen module in the
// name policy's reference list; it only hashes the file.
const FROZEN_IDENTIFIERS_FILE: &str = concat!("src/runtime/legacy", "_names.rs");
const FROZEN_IDENTIFIERS_PATH: &str = concat!("crate::runtime::legacy", "_names");

/// Source rows to published and physically captured history: the importer,
/// reader, decoders, projection, stages and kept archives; the pack, fragment,
/// physical publication and update writers; the Hub's durable materialisation;
/// the session folding the projection calls; the identifiers and wire types
/// whose bytes enter published digests; the Compute crate's cleaner and
/// rasteriser, which shape the signed prepared months.
const GUARDED_ROOTS: &[&str] = &[
    "src/import",
    "src/sync",
    "src/storage/db.rs",
    "src/storage/db",
    "src/runtime/lifecycle.rs",
    "src/runtime/lifecycle",
    FROZEN_IDENTIFIERS_FILE,
    "src/geo/location.rs",
    "src/geo/geofence_validation.rs",
    "src/api/protocol.rs",
    "compute/src",
];

/// Paths under a root that shape no published or captured history, with why.
/// A path here is a file or a whole directory.
const EXCLUDED: &[(&str, &str)] = &[
    ("src/import/source_db/progress.rs", "operator progress reporting; writes no history"),
    ("src/import/source_db/performance_profile.rs", "host-local COPY parallelism; never changes a row"),
    ("src/import/source_db/reader/diagnostics.rs", "error and diagnostic text"),
    ("src/import/source_db/reader/credentials.rs", "source password handling"),
    ("src/import/source_db/reader/connection.rs", "TLS connection setup and lifetime"),
    (
        "src/import/source_db/importer/repair_journey_fixture.rs",
        "test builders, compiled only for tests and the journey-doubles feature",
    ),
    ("src/sync/physical_live.rs", "the live wire; a history pass neither runs nor replays it"),
    ("src/sync/physical_live", "the live wire; a history pass neither runs nor replays it"),
    ("src/storage/db/access_models.rs", "device access records"),
    ("src/storage/db/auth_state.rs", "authentication state"),
    ("src/storage/db/credential_migration.rs", "credential storage"),
    ("src/storage/db/credential_migration", "credential storage"),
    ("src/storage/db/credential_pairs.rs", "pairing credentials"),
    ("src/storage/db/device_credentials.rs", "device credentials"),
    ("src/storage/db/device_grants.rs", "device grants"),
    ("src/storage/db/geocoder_provider_state.rs", "geocoder provider settings"),
    ("src/storage/db/receiver_state.rs", "telemetry receiver state"),
];

/// How a `crate::` path used by a guarded source is covered.
#[derive(Debug, Clone, Copy)]
enum Coverage {
    /// Resolves to these guarded files or directories.
    Guarded(&'static [&'static str]),
    /// Outside the roots and shapes no published history: why.
    Outside(&'static str),
}

/// Every `crate::` path prefix, and every local crate, the guarded sources
/// use. A local crate's own `crate::` paths are read under its Rust name. The
/// longest matching prefix decides.
const DEPENDENCIES: &[(&str, Coverage)] = &[
    ("crate::import", Coverage::Guarded(&["src/import"])),
    ("crate::source_db_direct", Coverage::Guarded(&["src/import/source_db/direct.rs"])),
    ("crate::source_db_fragments", Coverage::Guarded(&["src/import/source_db/fragments.rs"])),
    ("crate::source_db_import", Coverage::Guarded(&["src/import/source_db/importer.rs"])),
    ("crate::source_db_parity", Coverage::Guarded(&["src/import/source_db/parity.rs"])),
    ("crate::source_db_projection", Coverage::Guarded(&["src/import/source_db/projection.rs"])),
    ("crate::import_projection_state", Coverage::Guarded(&["src/import/source_db/projection_state.rs"])),
    ("crate::source_db_reader", Coverage::Guarded(&["src/import/source_db/reader.rs"])),
    ("crate::source_db_schema", Coverage::Guarded(&["src/import/source_db/schema.rs"])),
    ("crate::source_db_connection", Coverage::Guarded(&["src/import/source_db/source.rs"])),
    ("crate::source_db_stage", Coverage::Guarded(&["src/import/source_db/stage.rs"])),
    ("crate::source_db_progress", Coverage::Outside("operator progress reporting")),
    ("crate::db", Coverage::Guarded(&["src/storage/db.rs"])),
    ("crate::storage::db", Coverage::Guarded(&["src/storage/db.rs"])),
    ("crate::sync", Coverage::Guarded(&["src/sync"])),
    ("crate::hub_pack", Coverage::Guarded(&["src/sync/hub_pack.rs"])),
    ("crate::physical_fragments", Coverage::Guarded(&["src/sync/physical_fragments.rs"])),
    ("crate::physical_publication", Coverage::Guarded(&["src/sync/physical_publication.rs"])),
    ("crate::updates_delivery", Coverage::Guarded(&["src/sync/updates_delivery.rs"])),
    ("crate::updates_logical", Coverage::Guarded(&["src/sync/updates_logical.rs"])),
    ("crate::manifest_signing", Coverage::Guarded(&["src/sync/manifest_signing.rs"])),
    ("crate::lifecycle", Coverage::Guarded(&["src/runtime/lifecycle.rs"])),
    ("crate::runtime::lifecycle", Coverage::Guarded(&["src/runtime/lifecycle.rs"])),
    (FROZEN_IDENTIFIERS_PATH, Coverage::Guarded(&[FROZEN_IDENTIFIERS_FILE])),
    ("crate::location", Coverage::Guarded(&["src/geo/location.rs"])),
    ("crate::geo::location", Coverage::Guarded(&["src/geo/location.rs"])),
    ("crate::geo::geofence_validation", Coverage::Guarded(&["src/geo/geofence_validation.rs"])),
    ("crate::protocol", Coverage::Guarded(&["src/api/protocol.rs"])),
    ("crate::auth", Coverage::Outside("credentials and sign-in")),
    ("crate::credentials", Coverage::Outside("the source password")),
    ("crate::crypto", Coverage::Outside("the TLS provider")),
    ("crate::legacy_auth", Coverage::Outside("authentication state read by readiness")),
    ("crate::config", Coverage::Outside("collector settings read by readiness")),
    ("crate::collection", Coverage::Outside("the recorder writes source observations, not their projection")),
    ("crate::tesla_stream", Coverage::Outside("the live stream parser; a history pass reads no stream")),
    ("crate::data_recovery", Coverage::Outside("backup pins of existing files")),
    ("crate::durability_fault", Coverage::Outside("fault injection points")),
    ("crate::platform", Coverage::Outside("file and directory helpers and cancellation of private handback work")),
    ("crate::hub_user_process", Coverage::Outside("the user process that may open a Hub store")),
    ("crate::runtime::development_event_log", Coverage::Outside("development event log")),
    ("crate::runtime::history_rebuild", Coverage::Outside("when a rebuild runs, not what it publishes")),
    ("crate::runtime::history_refresh", Coverage::Outside("when a refresh runs, not what it publishes")),
    ("crate::runtime::recorder_freshness", Coverage::Outside("recorder status and event reporting")),
    ("crate::runtime::operator", Coverage::Outside("operator messages and the handback gate clock")),
    ("crate::runtime::name_test_support", Coverage::Outside("test support")),
    ("crate::server", Coverage::Outside("HTTP header names and routing")),
    ("crate::terrain", Coverage::Outside("a terrain tile identifier type")),
    ("crate::private_tempdir", Coverage::Outside("test temporary directories")),
    ("crate::source_commit", Coverage::Outside("the build identity, deliberately not part of the revision")),
    ("tesatlas_compute", Coverage::Guarded(&["compute/src"])),
];

/// What a ledger entry decided about the guarded sources it records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// The first entry: the sources as I11 first pinned them.
    Introduced,
    /// `HISTORY_PROJECTION_REVISION` moved up by one in the same change.
    Bumped,
    /// Reviewed: no output change. The history published for the same
    /// source rows cannot differ, and why (a sentence a reviewer can check).
    NoOutputChange(&'static str),
}

#[derive(Debug, Clone, Copy)]
struct Pin {
    revision: u32,
    sources: &'static str,
    decision: Decision,
}

/// Append-only. A change to the guarded sources appends one entry; an
/// existing entry is never edited. Review checks the decision.
const LEDGER: &[Pin] = &[
    Pin {
        revision: 1,
        sources: "d37b6e6da7324a3ba8f90d5f77603f8fb6ff03f64df0673fc14578e2b7489ebe",
        decision: Decision::Introduced,
    },
    Pin {
        revision: 1,
        sources: "4e23e44179f0f138bd23d2aaf090eed90409bb2223a9421a7be53ebac849d592",
        decision: Decision::NoOutputChange(
            "I11 review: the guarded set gained the Compute crate's sources (compute/src); no guarded source changed",
        ),
    },
    Pin {
        revision: 1,
        sources: "2f0fc28ccf49ba9dee6bcbbc007e591aed35ce96d71aa48f3be39e9851b3f6ac",
        decision: Decision::NoOutputChange(
            "main-1211 merge: the hand-back fix changed collection_coverage.rs only; an import-only store never holds the always-on recorder key, so the hand-back writes nothing there and its import projection is unchanged",
        ),
    },
    Pin {
        revision: 1,
        sources: "b525a6961cc3c41916b56a870c1bbc668f29a8fb63a1593a085f678ad0ce5dcb",
        decision: Decision::NoOutputChange(
            "Shutdown only interrupts private service handback builds before admission; the committed import capture is retried with the same projection and publication rules.",
        ),
    },
    Pin {
        revision: 1,
        sources: "aa502e787e03448a1e1c56693cba42e50fecc357bd92177b90ee0b8e2c3af044",
        decision: Decision::NoOutputChange(
            "Store schema 85 keeps the exact I11 checkpoint key. Other schemas invalidate reuse, with no change to decoding, projection or published history.",
        ),
    },
    Pin {
        revision: 1,
        sources: "16dcefb1eb5bf292b43089ba44e270933e092f86fb7ee2818162783a00bc7629",
        decision: Decision::NoOutputChange(
            "The projector retains the schema 85 key across store migrations. Only refresh and archive reuse eligibility change. Capture, decoding and published rows are unchanged.",
        ),
    },
    Pin {
        revision: 1,
        sources: "b77a0781e3946cf6d7b31264ed27580312b5f14e3bd492e6238c1317aa5c7d84",
        decision: Decision::NoOutputChange(
            "I8 records and reads source observation times for recorder status only; the probe verdict, import rows, projection and pack bytes are unchanged.",
        ),
    },
    Pin {
        revision: 1,
        sources: "ee1d9ee3671f8617d8c5df392c8252c3cfd3a3cf88c64080b31affc1bab086de",
        decision: Decision::NoOutputChange(
            "Recorder status reads the existing takeover mark and observation clocks in one read-only snapshot. Import capture, watermarks and published history are untouched.",
        ),
    },
    Pin {
        revision: 1,
        sources: "d353e2a3a82eafd688d230ba271ab6f34aaba6811b88095836bc33f63fe81258",
        decision: Decision::NoOutputChange(
            "Only the best-effort recorder status SELECT is bounded. It supplies no rows to import, changes no tail verdict and does not shape captured or published history.",
        ),
    },
    Pin {
        revision: 1,
        sources: "7578e840d41ce629a35ea7c800694159c4574f265c6200242d4342a50ef2e968",
        decision: Decision::NoOutputChange(
            "Discovery and recorder ownership are read only to report liveness. Neither changes stored observations, import selection, projection nor publication.",
        ),
    },
    Pin {
        revision: 1,
        sources: "aa847e34aae80a8d82b22d5ba77983245cf20ad3caa011a51d831e0cb38ba12f",
        decision: Decision::NoOutputChange(
            "Only bounded refresh admission and timing change. The same source rows use the same projection, session ownership rules, full import and pack writers.",
        ),
    },
    Pin {
        revision: 1,
        sources: "a4c0a638f8dbc1cacbbb9d7c6b2a81e71d8006f771d32a5c812d3f3d72e29530",
        decision: Decision::NoOutputChange(
            "A refused incremental view drops stale cached routes before falling back. The full import reads the same source rows and writes the same history and packs.",
        ),
    },
    Pin {
        revision: 1,
        sources: "c2a54864f42f57614a63f4a5510e6bd6596be33869d0dcaaa058d53dbd6850b0",
        decision: Decision::NoOutputChange(
            "Only the choice of refresh path changes for short histories. The projection, ownership rules and full import writers for the same source rows are unchanged.",
        ),
    },
    Pin {
        revision: 1,
        sources: "bc255aaec6d0f0721e04bf1052bda49771f018b4eb350fb23ba3f79cb458684e",
        decision: Decision::NoOutputChange(
            "Isolating a failed lifecycle close only admits imports that were previously blocked. Successful closes, coverage for those vehicles and the projection of the same stored rows are unchanged.",
        ),
    },
    // An open session sealed at hand-back excludes the repeated source child.
    Pin {
        revision: 2,
        sources: "8e8f64bead26c4f8fe4ab91a9536a33eebc8256e9a37d905492d50eebf7ad3e5",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 2,
        sources: "aafc9f7e0813c26a5ddfaf5482b374d670c58ecec11d1ca9a64aaa7c2665b462",
        decision: Decision::NoOutputChange(
            "Only free-space admission changes: a stage is admitted page by page instead of reserving its cap, and the full snapshot is admitted for the stage's real bytes. Rows, projection and pack contents are unchanged.",
        ),
    },
    Pin {
        revision: 2,
        sources: "44b0b5d937e74d969f6e2960a553550c28472d4bca25851f4bf20156e7f7569f",
        decision: Decision::NoOutputChange(
            "Only free-space admission changes: each stage page is admitted with the journal and new pages its transaction can write. Rows, projection and pack contents are unchanged.",
        ),
    },
    Pin {
        revision: 2,
        sources: "f158b2136b1228619a0ab34fee5684d2d4ff97c3f2957f73dc82b622c8388024",
        decision: Decision::NoOutputChange(
            "Refresh bases add recorder enum digests by value beside the legacy ones and record them on an unchanged refresh. Only change detection moves; capture, decoding, projection and published rows for the same source rows are unchanged.",
        ),
    },
    Pin {
        revision: 2,
        sources: "f038429d6159a83a8f411fbc952e85e0391e3246486ce1bd9481788e12959922",
        decision: Decision::NoOutputChange(
            "Physical heads also get hub-sync-v1@1.8.0 stable chunks, a second representation catalogued beside the head-bound packs. Head-bound packs, manifests, digests and published rows for the same source rows are unchanged.",
        ),
    },
    Pin {
        revision: 2,
        sources: "ee11f3f59c90fb674af166fc0044c21172582dcd3e328e80fcb028ca6f7120d6",
        decision: Decision::NoOutputChange(
            "The 1.8.0 stable chunks carry the root rows once, in a first roots chunk, and the zstd worker count is pinned at 4, whose output equals every other worker count. Head-bound packs, manifests, digests and published rows for the same source rows are unchanged.",
        ),
    },
    Pin {
        revision: 2,
        sources: "81323b4ce3eb858a4889d7336baa49ed7cdd9464ca21e9c88d715b4d92bcdeb4",
        decision: Decision::NoOutputChange(
            "A rejected source TLS certificate now names itself in the connection error text and a reader error predicate. Only the displayed message moves; capture, decoding, projection and published rows for the same source rows are unchanged.",
        ),
    },
    // A head leaves out the open drive or charge the recorder is still
    // writing (with its children and the relation rows only it names), so the
    // physical history published for a stage holding one differs.
    Pin {
        revision: 3,
        sources: "46590eee12a5ae18de85c0ae32e0fa6e6d1c175a5f7a34d9d06385fc02f92a99",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 3,
        sources: "c9f99c04084f6debe50704f94d5252ceb93c53360694a94e5c6c46dae97737fc",
        decision: Decision::NoOutputChange(
            "Native recording and takeover change how new observations are retained. Import still folds the same charge fields and omits open sessions. Stable pack verification and durable bundle selection affect delivery only. The same imported rows produce the same history and pack bytes.",
        ),
    },
    Pin {
        revision: 3,
        sources: "5b4c01f3d625ca8e61920a98f4d4822e2d4fdc181c12339d141b256ce37dccf4",
        decision: Decision::NoOutputChange(
            "Only elapsed minutes at native session closure change. Imports keep their stored duration and use the same sample display and charger kind folds.",
        ),
    },
    Pin {
        revision: 3,
        sources: "324c1048d0404655ccd980907ba7f9fa2bb3eb887b2678273bae4bd95634e645",
        decision: Decision::NoOutputChange(
            "Rebase a native open charge when a later odometer disproves continuation. The optional counter readings and the session fee are collector state. Imported rows and historical projections are unchanged.",
        ),
    },
    Pin {
        revision: 3,
        sources: "fba14ec0b61ca619c9bb12c47b781ec77bb27b14c108c19620ec4f640d2ae04f",
        decision: Decision::NoOutputChange(
            "Legacy bundle selection now declines ambiguity across rollback. The offer trigger guards a device decision only. The physical stage and every imported or published row are unchanged.",
        ),
    },
    Pin {
        revision: 3,
        sources: "913c462d329644b00b10ded3d90ec78a6bec1c2e5508417ac540b2a21cbe6d3e",
        decision: Decision::NoOutputChange(
            "Add local transactional progress marks and read-only collector diagnostics. No source import, projection row, pack membership or identity changes.",
        ),
    },
    Pin {
        revision: 3,
        sources: "0236c4ab685ee32438a9faebab10a995c2caff4bf8aa08a731ccbfaceedf98df",
        decision: Decision::NoOutputChange(
            "Preserve a queued live position between moving polls. Only collector open-drive state and new live observations change. The mapping and physical capture of the same imported history rows are unchanged.",
        ),
    },
    Pin {
        revision: 3,
        sources: "57d4abe063fe5a923711cd0769547751164d8f7794e12869452d53473f166de2",
        decision: Decision::NoOutputChange(
            "Sync the replay directory entry before capture and adoption on every attempt. Recover interrupted private spool creation and cleanup in dependency order. Neither change alters selected rows, projection rules or pack encoding.",
        ),
    },
    Pin {
        revision: 4,
        sources: "56bca5abb0814b448ef5c0561217fe4703ec4013dc4ad48639e796e0cbcdcae7",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 4,
        sources: "d91f6a17d8394fa71abd0ed71a099ef3b850eb247de0ce046703c5732172ccef",
        decision: Decision::NoOutputChange(
            "Interrupted publication reuses the rows already read by its seam. The same snapshot produces the same head. Only later concurrent writes move to their own subsequent publication.",
        ),
    },
    Pin {
        revision: 4,
        sources: "b482cb80e9bdf27d43494aa2d943561243c75126ccc901d610cf20e5470f0eda",
        decision: Decision::NoOutputChange(
            "Check now retries a refused physical head after an idle repair pass. The scheduling outcome changes without editing any input or projected row.",
        ),
    },
    Pin {
        revision: 4,
        sources: "718ae3e9bb0cb4924db4c8dfa7218d3b091e88a8be5a523984ced898961c976d",
        decision: Decision::NoOutputChange(
            "Only a moving live poll overtaken by stream frames can fill the open drive. No source history projection or checkpoint is changed.",
        ),
    },
    Pin {
        revision: 4,
        sources: "c3e2f24976e35e90c69eb310ce91f54159cbc9e63ea8bbd853e0b438b06b6825",
        decision: Decision::NoOutputChange(
            "Handback reports a local admission refusal and continues with other vehicles. This changes no source row, projection or checkpoint.",
        ),
    },
    Pin {
        revision: 4,
        sources: "6f67551f4bcb38ef4fa77cf66fffe14dfa1ba9f5aaa8892a1a83b46c0362cd73",
        decision: Decision::NoOutputChange(
            "Pending source routes return a retryable read response. Public reads share a snapshot without changing the projection, import checkpoints or stored positions.",
        ),
    },
    Pin {
        revision: 4,
        sources: "54424932e606d9050a4c68baf27739b74551ad79c9f247d0aedbde97d35a1747",
        decision: Decision::NoOutputChange(
            "Check disk space and constrain main-file growth before editing a sealed stage. Admitted edits apply the same rows in the same transaction.",
        ),
    },
    Pin {
        revision: 4,
        sources: "687f7778734cc788e88dbacc9794c64f6aad6b50bbf3499007a64a163b216c4b",
        decision: Decision::NoOutputChange(
            "After service rebuild, use the existing bounded read-model route pass and retry if more are due. No capture, session projection or pack output changes.",
        ),
    },
    Pin {
        revision: 4,
        sources: "1b4b6bae7bdfcdb99a5377e0010f5b8886834d624f1da6938a615bcb00b340a8",
        decision: Decision::NoOutputChange(
            "A complete live vehicle group also supplies a service-mode omission when only its odometer is present. This affects new collector sessions only. Imported session timestamps and projected historical rows do not change.",
        ),
    },
    Pin {
        revision: 5,
        sources: "591e5793b9dbe3b6eb7140191e75ca9e30274b22ea27a42093f445570051eaf8",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 5,
        sources: "52b2456dd45d7c10986c4d52c29bc65106f314a7327af51c58557373678ef9e2",
        decision: Decision::NoOutputChange(
            "Decimal midpoint checks apply to new native observations and owner entries. Closed source sessions still copy the supplied counters and costs, and the shared import fold only selects charger fields. Importing the same rows produces the same digests and packs.",
        ),
    },
    Pin {
        revision: 5,
        sources: "b5aba3e19d42798a9ae9e641f4d8bac5cd2e6455e1ffff63b864aa8e071da4ec",
        decision: Decision::NoOutputChange(
            "Reusing prepared statements while materialising closed sessions leaves the SQL, row bindings, iteration order and transaction boundaries unchanged. Identical source rows still yield identical packs.",
        ),
    },
    Pin {
        revision: 5,
        sources: "ea2f2df5e54308bf7bb355690e403b523b50bf694b45d63cfe68636848243661",
        decision: Decision::NoOutputChange(
            "Rechecking a selected physical head before granting download leases changes offer admission only. The imported rows, pack bodies and published head identities are unchanged.",
        ),
    },
    Pin {
        revision: 5,
        sources: "8120a1fad6918214ffae91c6e413bf5a9a7e9ca82ff47718e75157cfdbf65bcf",
        decision: Decision::NoOutputChange(
            "Keep expired offer digests out of encrypted backups until file removal. Lease accounting and sweep metadata do not change projected history.",
        ),
    },
    Pin {
        revision: 5,
        sources: "995416bc6e3f2c15f25f9eabe5df0949938631e34de50e4da725c9eceb0fcc85",
        decision: Decision::NoOutputChange(
            "Retry temporary source I/O and ambiguous SQLite space failures while rebasing. No changes to the fold, projection rows or encoded packs.",
        ),
    },
    Pin {
        revision: 5,
        sources: "db67df661409e702f7018c04dff4cae751bc0a686112e1f0dbb11883fcc985a2",
        decision: Decision::NoOutputChange(
            "Order the final seam lease commit with failed coverage writes. Only admission and rollback of offers change, never projected rows or packs.",
        ),
    },
    Pin {
        revision: 5,
        sources: "57fc58b169af8a63653c0b10ce1cf928375ef9926e3605761fc949be15174b30",
        decision: Decision::NoOutputChange(
            "Check the pack map, physical catalogue and compatibility lineage under one read-only snapshot. No projector, publication, row or wire changes.",
        ),
    },
    Pin {
        revision: 5,
        sources: "92d3739c63251e1979fde8b200dfcedc2bb2260d98d8e264a6a1f17ee349ff42",
        decision: Decision::NoOutputChange(
            "Standalone positions already travel in the direct position stream and the physical snapshot. Page their duplicate local import seed and compare the sealed rows at cutover. Neither the source projection nor any pack row changes.",
        ),
    },
    Pin {
        revision: 5,
        sources: "7ee9cf8b175a2b6f5a3b0c63c2cb67330495f5fd510a43d85d0705b9a00a922d",
        decision: Decision::NoOutputChange(
            "Rustfmt only on changed code. Formatting each source before and after gives identical bytes. No change to projected history or wire format.",
        ),
    },
    Pin {
        revision: 5,
        sources: "b2f062833571a7bebf90f6fe0cc715933f114f413fcb9e0bc6f0e97a193705de",
        decision: Decision::NoOutputChange(
            "Expose verified local lease recovery in operator status only. The diagnostic metadata never changes published rows, sessions or the protocol.",
        ),
    },
    Pin {
        revision: 5,
        sources: "ac194210a869fb5a8e985ba9957525f423d8d57cf9da629db59279a3d64732fd",
        decision: Decision::NoOutputChange(
            "Retain measured live stream points across moving polls. No change to source database projection or stored historical rows.",
        ),
    },
    Pin {
        revision: 5,
        sources: "7dc14a13ab31f3312ed9fa72cbde614f27fc5630506ab900ff1d4adcaa0f4bb7",
        decision: Decision::NoOutputChange(
            "Clarify the storage comment on repeated online discovery. Collector ordering changes do not affect imported projections or existing rows.",
        ),
    },
    Pin {
        revision: 5,
        sources: "70b5c17ffc292dbeb88b380d685f9fec8524ce5fb892102d82564a6ba9d04239",
        decision: Decision::NoOutputChange(
            "Register the exact source and vehicle together. Only local identity admission changes, with no change to imported rows or published projections.",
        ),
    },
    Pin {
        revision: 5,
        sources: "5ee751895268a0ed858f89cf5cb423ce40cec4d215d1ff7646e0be8a099bf60e",
        decision: Decision::NoOutputChange(
            "Expose the existing store directory validator to read-only startup preflight. No history inputs, materialised rows or published bytes change.",
        ),
    },
    Pin {
        revision: 5,
        sources: "dbb9d741561bfa7e37887554e27bf06b6c96a45caa98374398e3aeca7438c90c",
        decision: Decision::NoOutputChange(
            "Only the free-space check and checkpoint retry after the v81 import state migration change. Source decoding, durable history and published projections are unchanged.",
        ),
    },
    Pin {
        revision: 5,
        sources: "810eef99a30627e7554693b5a3a941c801708a61e079a826b80f1265418d5f29",
        decision: Decision::NoOutputChange(
            "Only repair admission and reporting change. An unrepresentable planned component leaves other candidates eligible. The source projection and each successful repair produce the same rows.",
        ),
    },
    Pin {
        revision: 5,
        sources: "6a0b7611a559027272aa42e100a6b13d585bf6144b8c9d76f8f8e958f44dadbf",
        decision: Decision::NoOutputChange(
            "Owner edits now merge with the latest settings in one writer transaction. The settings payload format and the projection of a given source history are unchanged.",
        ),
    },
    Pin {
        revision: 5,
        sources: "3092c7e9509244c2bd5c41530831b80ae6866669b408e5022899bccf8431cca7",
        decision: Decision::NoOutputChange(
            "Pin the existing temporary comparison name and recognise abandoned SQLite scratch and rollback journals during gated cleanup. The compared rows and published bytes do not change.",
        ),
    },
    Pin {
        revision: 5,
        sources: "d1b882764583d55bbd431c2c959801865bcd795fefdfe0a731dcf03e65f4a4a0",
        decision: Decision::NoOutputChange(
            "Pin decoded inspection files across processes and sweep abandoned copies under the publication gate. Verification reads the same bytes and produces the same lineage and projection.",
        ),
    },
    Pin {
        revision: 5,
        sources: "7caec8311c990f1573fdd5c2eb2913e656face2670c0edb8f21c2f93c1331ef4",
        decision: Decision::NoOutputChange(
            "Watermark counts, writer space limits, rollback cleanup, recorder gaps and lease recovery affect accounting or failed writes. Repair capture retains the same candidate rows, and the bounded SQLite writer produces identical successful packs. The imported projection and capture are unchanged.",
        ),
    },
    Pin {
        revision: 5,
        sources: "d67b99874ea95359eab5b2c0a976b02f5b9228df0a7f8262644dad5948190d4e",
        decision: Decision::NoOutputChange(
            "Build the first physical snapshot for recorder-only vehicles without changing source history. The recorder path excludes import heads, intents, revisions and kept stages, retains the source car key for every import and leaves existing capture and projected rows intact.",
        ),
    },
    Pin {
        revision: 5,
        sources: "73b78207c1e6a7a3d50e1afce9c93cc9c34466daf73675395cc0e7ef485a13c3",
        decision: Decision::NoOutputChange(
            "Issue 326: only new continuous observations gain short trips measured between emitted positions. Parked odometer diagnostics remain local. No change to projection, checkpoints or physical capture of the same imported rows.",
        ),
    },
    Pin {
        revision: 5,
        sources: "9080fc0f525df0c4293b7562c687f372f3c504c3209730d97d2e451675e6ead4",
        decision: Decision::NoOutputChange(
            "Issue 239: capacity admission previews the exact same published seam forms, then rolls back the spool. It neither changes the emitted rows of an admitted successor nor invalidates a prior projection.",
        ),
    },
    Pin {
        revision: 5,
        sources: "dfdc9b738d4f617f33bd52af1fc2e015cca2d6fdfff9d62fff2caaf5c910d038",
        decision: Decision::NoOutputChange(
            "Issue 326: only continuous recorder short trips and their per-car movement diagnostic change. Source rows and imported projection snapshots use neither rule.",
        ),
    },
    Pin {
        revision: 5,
        sources: "3a11223313058e8ff46483ed81a64a2bd0236ecde8c060e2da58b68e5534955a",
        decision: Decision::NoOutputChange(
            "PR 317: identical read-only coordinate checks on completed delta packs now use fixed SELECT statements. Same columns, validity rules and import output.",
        ),
    },
    Pin {
        revision: 5,
        sources: "eb9575f9c76cb131e18cd73716e51bc11bb23d6ac37dd2070ee0b02602bc49a2",
        decision: Decision::NoOutputChange(
            "Issue 326: disclose distance outside recorded drive boundaries only in Linux continuous recording. No changes to imported rows, route points or published projection.",
        ),
    },
    Pin {
        revision: 5,
        sources: "caea9beb1f27b47ea7ae1b9958279b6eec11a62a3ca6ac1be8ffd48509b09d44",
        decision: Decision::NoOutputChange(
            "Issue 326: use corroborated parked odometer evidence only with endpoints retained by the Linux continuous writer. Imported open sessions have no such endpoints. No change to the source projection.",
        ),
    },
    Pin {
        revision: 5,
        sources: "51746ce27185a4a9f1b3a56e20df4cf07a0edea9b3224bc684a25b739b882a45",
        decision: Decision::NoOutputChange(
            "Issue 249 changes only nearest-position lookup in the sorted per-car handback list. The minimum absolute time difference, earlier time and lowest ID are unchanged, including duplicates, extremes and the empty-list source fallback.",
        ),
    },
    Pin {
        revision: 5,
        sources: "cc5fbfbe2e56b88bbd2a370c0158013b1a0f8776d226675ed0e8eda79f53e9ff",
        decision: Decision::NoOutputChange(
            "Issue 234 preserves the database path before connection, reports the integer type already required by pinned car settings, and discards an unpublished stage on cancellation. Given the same source rows, successful capture, decoding and publication are unchanged.",
        ),
    },
    Pin {
        revision: 6,
        sources: "fb6021c39dfaef246a4e82f2a32bdc4de9b779b11bad023313bad651423f1e43",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 6,
        sources: "85f1ebb10b08509a7947fa728107e6970687fb09a0eabed40c8eeb241d16e861",
        decision: Decision::NoOutputChange(
            "Use the same serde_json encoder to count bytes without retaining them. The direct charge recorder still hashes before the same fragment check. The changed-row spool rejection describes the existing ceiling.",
        ),
    },
    Pin {
        revision: 6,
        sources: "248ad5a440d3173e947e143b204a108ce48963863cebdc9f9f30acfb4e792bab",
        decision: Decision::NoOutputChange(
            "A changed compatibility commit retires the superseded publication intent that restart already discarded. Only backup and sweep holds change. The revision, projected history and physical head are identical.",
        ),
    },
    Pin {
        revision: 7,
        sources: "6f98e05967432108f0ffb09da71febe3b7d810a089215aa7a2c494419fde8f83",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 7,
        sources: "e77df6b8be9ff39671cbdfbe6d52f02f4d8c2ed54bde872f07ab1de85061dc9b",
        decision: Decision::NoOutputChange(
            "After publishing the recorder roots, handback records their highest state ID beside the receipt for the next scheduling check. It reads the already selected states and changes no source rows, pack contents, coverage or projection for an identical snapshot.",
        ),
    },
    Pin {
        revision: 7,
        sources: "c6fb31308e012df9aa0ad5099e253a4629b1afbf10dc3b17cc009e9235397c25",
        decision: Decision::NoOutputChange(
            "A matching position prefix keeps a verified neighbouring JSON route readable during refresh. A different capture or restart still invalidates the range. The same source rows are imported and projected, with identical packs, digests and checkpoint encoding.",
        ),
    },
    Pin {
        revision: 7,
        sources: "df9b7a3f4836dee59252e7c3640e64a6ec333a8f7ba82b9c034803882ecc3eb0",
        decision: Decision::NoOutputChange(
            "Catalogue backups hold one deferred read snapshot across SQLite page batches. This bounds work under concurrent recorder commits without changing source reads, capture, projection rows, pack bytes or digests.",
        ),
    },
    Pin {
        revision: 7,
        sources: "6f91270fec5aa34c8c683a705660870e493029e1538834d53a9495e2956e4c6f",
        decision: Decision::NoOutputChange(
            "A supervised collector lease renewal waits at most 250 ms for a busy writer before deferring to the next heartbeat. This connection updates only the lease. Import queries, materialised history, projection rules and stored digests remain unchanged.",
        ),
    },
    Pin {
        revision: 7,
        sources: "e2028509ebbfee4b22048476585ff887a5da39fda89ba282aa81b9bacb4b9cb3",
        decision: Decision::NoOutputChange(
            "The JSON route cache keeps a route already read by the incremental view only while its stored bytes and checkpoint still match. Returning to the published head retires stale routes. This changes cache validity alone. The same source positions, physical archives, packs and history digests are produced.",
        ),
    },
    Pin {
        revision: 7,
        sources: "caecad0876f6fbdcd3fc3914ff584d396ba0bf41979ba1bf884d4784c4bf9fb9",
        decision: Decision::NoOutputChange(
            "Compare the sealed transfer against a read snapshot before locking the writer for sparse direct successors. The same authenticated row digests, binding and import head are installed atomically. No source capture, history projection or served bytes change.",
        ),
    },
    Pin {
        revision: 7,
        sources: "557912fceef6753313b3548edf13fab9a6b5485b5199309804cbd9fc44b5700e",
        decision: Decision::NoOutputChange(
            "The tail reader checks an earlier range for late positions of a changed drive on the same snapshot. This brings the route cache and its change detection forward. Full capture still reads the identical ranges with the same row digests, projection, physical archives and published packs.",
        ),
    },
    Pin {
        revision: 7,
        sources: "1a279283fa88378117cdde0f5882def18c8a5c2dca8d778547371d552755cc9f",
        decision: Decision::NoOutputChange(
            "Rename the gearless speed regression to describe its existing drive-opening assertions. No lifecycle or imported output changed.",
        ),
    },
    Pin {
        revision: 7,
        sources: "dfa88090ddbb5f259a979054b90ec921cb2800028083551b93772b9752472c3e",
        decision: Decision::NoOutputChange(
            "Read the existing per-vehicle receiver state with its current snapshot to age individual measurements. This read-only summary path does not project or publish imported history.",
        ),
    },    Pin {
        revision: 7,
        sources: "22f5ae883f7df67f6d0caf138eacd74c2445a486b179ed867cf315a9e5cc2f10",
        decision: Decision::NoOutputChange(
            "A month with no drives skips the positions scan it never used, a single row larger than the byte target is refused after a flush instead of written oversized, and the sealed-stage publisher takes an injected clock in tests. Rows that published before produce the same fragments, packs and served bytes.",
        ),
    },
    Pin {
        revision: 7,
        sources: "1baeb0a16c88f9e693d711c6ad25235b0600ca1ffcc669c3001f6728bfbdacf1",
        decision: Decision::NoOutputChange(
            "A busy WAL checkpoint during import-state compaction is logged and retried on the next open instead of refusing startup. The compaction steps, imported rows and published history are unchanged.",
        ),
    },
    Pin {
        revision: 7,
        sources: "5afa8af5fca12c1c106ac98a3b29796dca2ead421742de27599067738d057a11",
        decision: Decision::NoOutputChange(
            "The stream close drain skips a refused frame instead of stopping, busy writes leave the async worker, the stable chunk cache holds more entries and unretained pack cleanup reports what it removed. The same source rows still project to the same fragments, packs and served bytes.",
        ),
    },
    Pin {
        revision: 7,
        sources: "d1b4ab02f4bd2751c7d126e97f52b8cb920fe5d60d4775554e1515938de84c17",
        decision: Decision::NoOutputChange(
            "Live callers start the predecessor retention window at commit instead of at the sample time, and charge preflight reads each run of samples with a shared parent once. Retention timing and read cost change; the fragments, packs and served bytes for the same source rows do not.",
        ),
    },
    Pin {
        revision: 7,
        sources: "05bb5ff90bbcf2cfd40db0bdb5dc0767b964d60d243ca1b69de69156562e0a99",
        decision: Decision::NoOutputChange(
            "A charge sample without a required value is left out of a handback that was refused before, so no published state exists that could differ. The read session no longer ends while idle, route batches shrink after an oversized one, and an unused base of a Fleet source retires like an Owner one. Every other row still projects to the same fragments, packs and served bytes.",
        ),
    },
    Pin {
        revision: 7,
        sources: "eedbb0740d98e5274dd699939a4371c40641e5021cdfe8cf1198d6ac2d460338",
        decision: Decision::NoOutputChange(
            "The packs of replaced heads are also reclaimed while the service runs, and such a run may stop between two files. Reclaiming only deletes files that no head, retention, download, recovery path or backup pin needs; it projects and publishes nothing, so the fragments, packs and served bytes for the same source rows do not change.",
        ),
    },
    Pin {
        revision: 8,
        sources: "918af1abe1b337051f241a9b75525c107014dba9e0b88fc27ad83b3f5124f5e5",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 8,
        sources: "a2fa2434b468d956b63871f140e3041b10297a74d11ad7ebe0c05721d61f24ad",
        decision: Decision::NoOutputChange(
            "The changed-set code moved from import to sync and the build stop to platform, files were split, and functions and a pack layout that nothing used were removed. A change of state alone on a car that was never imported waits up to six hours, so only the time of that publication moves. The same source rows give the same fragments, packs and served bytes.",
        ),
    },
    Pin {
        revision: 8,
        sources: "e27e71b3f758ece01171b4fba37a8fdc092e8c0f32a63511df5c87026553d032",
        decision: Decision::NoOutputChange(
            "The positions and charge samples of a car that was never imported are read in pages instead of all at once, in the same order from one read transaction; test files and modules got new names; a refresh also counts the rows it leaves out. The same source rows give the same fragments, packs and served bytes.",
        ),
    },
    Pin {
        revision: 8,
        sources: "76d7157570df4cda9167ab619c4ea75655ef1dd2d4a5629641c0bd5f3628b141",
        decision: Decision::NoOutputChange(
            "Rust 1.100 renamed the atomic fetch_update to try_update. Two counters of injected test faults in db.rs call it by the new name; the operation is the same and no history is read, projected or written through them",
        ),
    },
    Pin {
        revision: 8,
        sources: "134dc4172c7158e9cfea11c3ece817474e062267a9c8ce60467bff022cf340c7",
        decision: Decision::NoOutputChange(
            "The paused Linux recorder work joins main. Its thirty changes were each reviewed at revision 7 as giving the same output: private staging and archive compression, space admission, the order of removals, reuse of a verified capture for corrected rows, and which observations the live recorder stores. A stage holds raw source rows, so the reading rules of revision 8 apply after it as before, and an archive of revision 7 is captured again. An unchanged import or rebuild at the fold trigger keeps its served base instead of publishing a fresh one. The same source rows give the same projected rows and packs.",
        ),
    },
    Pin {
        revision: 8,
        sources: "eb364a7de4413d2ec3413b809ff5e7724a48722906f21033e2abd931973bd3b7",
        decision: Decision::NoOutputChange(
            "The publication gate unlocks itself when it is dropped, and the recording reserve reads the free space through the function that backups use. Neither reads or writes a history row.",
        ),
    },
    Pin {
        revision: 8,
        sources: "7b1cf6b615f125076e70c2d593c9954088e1ed6a126fcd7fadfabe3b49f3f5e6",
        decision: Decision::NoOutputChange(
            "One more read for the recorder's progress report, the time of the last accepted contact of a car, and one shared list of record types. No import, projection or publication reads it.",
        ),
    },
    Pin {
        revision: 8,
        sources: "cf4433fa2010f73c811b7ae24a9b257bc06420183547c2997dbe33018772cc3e",
        decision: Decision::NoOutputChange(
            "The lifecycle steps note which rule opened or closed a charge and the store logs one line for each when it commits. The close step moved to a file of its own. No rule, row, sample or publication changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "4ae8bc8d2a74f5b966628cd5b5ce16081e952a2ceae57061ad149d4eba32896f",
        decision: Decision::NoOutputChange(
            "Free-space checks only. A hand-back checks its room before it decodes a kept archive and again before it builds a new head, a short capture or new head keeps its typed error, and migrate reads the committed import heads and counts a killed import's files before it creates a store. A run that has the room reads, projects and writes the same rows and packs",
        ),
    },
    Pin {
        revision: 8,
        sources: "69ce4c99c69e606bafaa1a8038f430e029c40457ab0d71044f61cf262c2d1f17",
        decision: Decision::NoOutputChange(
            "The recorder progress report also reads the stored reason word of a car's hold, for one service log line, and leaves it out of its JSON. No import, projection or publication reads it, and no row changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "2aa24b4ddaae8f332b23c5b49ff57cd8c971826ec8e1967d08b2e6ad4ef3418c",
        decision: Decision::NoOutputChange(
            "Read-only counts of the address lookup jobs for doctor, read in one transaction together with the last error of jobs being retried, and the retry delay moved unchanged into a function that the counts also use. No import, projection, lifecycle commit, publication or written row changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "ad41a7693a4f528b000e12678ac652ae1aa561c5ea7da9a04e637ac4b0d095a1",
        decision: Decision::NoOutputChange(
            "Lifecycle state only. An incremental history view commit retires an inherited open drive or charge that the source has ended or deleted, and gives a still-open charge its newer samples; the start of always-on recording retires one whose finished row the history holds, car by car; every car, drive, charge, sample, route, pack and journal row an import or publication writes is unchanged",
        ),
    },
    Pin {
        revision: 8,
        sources: "cfb0a250764fd64ce3e46b3735434ddeb844b653a333fb6d76009ad9fb8fd6b7",
        decision: Decision::NoOutputChange(
            "Read-only modules hand the stored rows and drive routes of one period to the export-history and export-gpx commands, and db.rs declares them. They write nothing, and no import, publication, row or pack changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "c9c280231fb1f0a473ef7f675be95c6cddb84f5ced911cedea669bec9977ca5f",
        decision: Decision::NoOutputChange(
            "A paused or complete charge now holds one low counter reading until the next charge reading, so observations the Hub records from a car can give one row where they gave two. It applies only to observations not yet processed: committed rows are not rewritten, and import and publication of recorder rows do not run these lifecycle steps.",
        ),
    },
    Pin {
        revision: 8,
        sources: "b52064277ea7e02ef9d5d1cc051d78cc23ceac49a00c5b5a7d3d41ed2fc52f22",
        decision: Decision::NoOutputChange(
            "A store keeps, in memory only, a refreshed login it could not yet write and the closing of a token request it still owes. No import, publication, row form or pack changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "961d2573a89a4ab75bacf5e52bfe76fbc3e02719c8adc0d6cd5be9b981fc21fd",
        decision: Decision::NoOutputChange(
            "Readiness no longer reports an unknown Fleet renewal while this process still owes the record of one never sent. No import, publication, row form or pack changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "3c3909cd0817024f7fc6932eac1817afa9330f8076c8519a348f31ba8752c263",
        decision: Decision::NoOutputChange(
            "The store's memory of a refresh gains a test-only read fault and a test-only query. No import, publication, row form or pack changes",
        ),
    },
    Pin {
        revision: 8,
        sources: "7b5682b7809c2ab4328997255a734726e5ea4d12276f55a40137941cc548f0b2",
        decision: Decision::NoOutputChange(
            "Delivery marks track how long a closed session cannot be fetched, discount unobserved time and retain the last reason across a failed publication. Only the report uses these hub_metadata marks. They change no imported rows, seals or published packs.",
        ),
    },
    Pin {
        revision: 8,
        sources: "4b40311d9767ce929002e08687a360d3e32a771079877bac6e6ab66d5c911cdb",
        decision: Decision::NoOutputChange(
            "The current view reads the usable battery level on the latest recorder position and retains its original observation time across gaps. Import capture, history rows, seals and published packs are unchanged.",
        ),
    },
    Pin {
        revision: 8,
        sources: "29a447069b55635a2d633a90ae713ef01e5c1c6aca476657e4e06da6f404c27a",
        decision: Decision::NoOutputChange(
            "Only new Owner readings carry the decisions about a Park or plug report overtaken by stored motion. The recorder import does not use these marks and projects the same rows and packs.",
        ),
    },
    Pin {
        revision: 8,
        sources: "d560c2456ea8f4e536d173019a6e99106585b55e0a6fefc57a37b23c0dec1e6e",
        decision: Decision::NoOutputChange(
            "An edit or removal of a stored position now tells the publisher that a new head is due. The rows, seals and packs produced from the same source have not changed.",
        ),
    },
    Pin {
        revision: 8,
        sources: "2b9b9d4be76156b3fe2fd555f55aa025ea948b85e65fc630b3473cbc540a61f3",
        decision: Decision::NoOutputChange(
            "The test for appending a range now says explicitly that it removes no stored position range. Only its expected result changes.",
        ),
    },
    Pin {
        revision: 9,
        sources: "9eefe5b4eba75c90566f122ec1aea00100cddc41d30f0f8a86c720390d3733e0",
        decision: Decision::Bumped,
    },
    Pin {
        revision: 9,
        sources: "06a1ef599bf25b9c508a97800ba7aee50b66e33220aa9d4a95aa155c5c7c97c0",
        decision: Decision::NoOutputChange(
            "Items that no code used are gone: four constants of the updates stream, one constructor of credential candidates and three location errors that nothing returned. No code that reads, folds or writes history changed.",
        ),
    },
    Pin {
        revision: 9,
        sources: "c6fb99beaec94b25abade277fc9729812cd473adeb27019b9399f41c94e455e2",
        decision: Decision::NoOutputChange(
            "The running collector and setup no longer replace a car's stored settings with the copy they read earlier, and a new car record takes the stored settings. No code that reads, folds or publishes the recorder's rows changed.",
        ),
    },
    Pin {
        revision: 9,
        sources: "4e981553546988040974d675bc8693d542d7d8e3fc7d776e5faf0a3a5711058b",
        decision: Decision::NoOutputChange(
            "A head of a car that was never imported is now always recorded as planned, so it stays offered after the car's first row. The head and its packs are the same.",
        ),
    },
    Pin {
        revision: 9,
        sources: "a3e6567b9f49d0811125e6eb20b2bfc0f541ba84ed9c2b67d608826fd51584c7",
        decision: Decision::NoOutputChange(
            "Fleet replay now checks for a continuing AC charge before treating a dip in the counter as a reset, and dates an odometer by its own reading. This only changes new observations. Importing and publishing the same recorder rows still gives the same result.",
        ),
    },
    Pin {
        revision: 9,
        sources: "3438f50f619605f7fd836fbcc4a624a1ec2bb66c7505375beab834f526e4c6b4",
        decision: Decision::NoOutputChange(
            "Only the close of new Hub charges can drop an empty continuation. Pricing is in a separate module with the same rules for existing charges. Counts and log times describe new observations. The same imported rows and existing history still produce the same packs.",
        ),
    },
    Pin {
        revision: 9,
        sources: "de8b7ea20a9012e24965c84e5a5d69c7aea65f6d6b2f06f2273b81cfa7352b2e",
        decision: Decision::NoOutputChange(
            "An unpriced timed continuation of a new Hub charge can later receive a cost. The retention check at close leaves imports, stored charges and their projection unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "e672556766e6cd912711ffa3c09a84ff5db87c3a084dc2ef2951a4d8bd1aa5c6",
        decision: Decision::NoOutputChange(
            "A read-only supervisor check requests publication when an imported car gains its first parked position. The existing planner and admission rules still supply the same history for the same rows and coverage.",
        ),
    },
    Pin {
        revision: 9,
        sources: "4546f1c07d85a54afe958212c187fc7f37ed9d37c74ab763afc2885baf5c149c",
        decision: Decision::NoOutputChange(
            "Charge decisions are logged after the transaction commits. The log holds no more than 32 entries per transaction and has no effect on the rows, packs or the imported history.",
        ),
    },
    Pin {
        revision: 9,
        sources: "b989e402a1777cd572756c1ea1b4398071c7be2797345a62a59b8c917ce583bf",
        decision: Decision::NoOutputChange(
            "The in-memory Fleet summary reuses the observation transaction. File-backed callers keep their store hooks and the import projection is unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "408dd7cfd6ec92c1306fbc8b53c35f92c16a7c7e40dacd3e207d43641aad7681",
        decision: Decision::NoOutputChange(
            "When an offline Fleet replay extends an older recording, it can pass the time of the previous odometer reading to the first new observation. Only the replay supplies that time. Neither the rows read from recorder history nor their projection into packs change.",
        ),
    },
    Pin {
        revision: 9,
        sources: "1cdda560d1db1385edbb97285623b974101a9821becbfe79696893756065042f",
        decision: Decision::NoOutputChange(
            "The shared observation writer documents the case where a signal completes a stored Fleet message. Only the offline replay supplies a corrected odometer time for that case. The history reader, imported rows and their packs are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "c401ba09aeeb41ec73bc6a5ee0d126c68a3ddba3ec2c9b8205db6c7e0266671a",
        decision: Decision::NoOutputChange(
            "Linux now compiles the recording reserve as a child module. Allocation, pressure thresholds and transaction writes stay the same. No projected row changes.",
        ),
    },
    Pin {
        revision: 9,
        sources: "7a495d88b6c9089d3996a54b2d78cc286df46b2abf9a8b8042c5d05dcbc3aa4c",
        decision: Decision::NoOutputChange(
            "Polling two more settings tables only schedules the existing comparison sooner. The comparison still reads the same selected car and global settings and produces the same rows for a given snapshot.",
        ),
    },
    Pin {
        revision: 9,
        sources: "891a9cb1935f6befb38266a1518147be279e460bb672cefe48b0352bd7a7f18d",
        decision: Decision::NoOutputChange(
            "The fixture now checks a positive value in a setting outside the published rows. All Rust changes are confined to the synthetic tests and their discovery markers.",
        ),
    },
    Pin {
        revision: 9,
        sources: "7731fbb7ccc4cc111c211cf881e63dc33caf8a70ce70ab9cdb54d173dfcde195",
        decision: Decision::NoOutputChange(
            "Pack replacement and cleanup warnings now omit the digest, staging path and raw error. The operations, receipts, projected data and published pack bytes are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "bfb358f289abc5d0eea8676bd40a6ccb4bef20e72797b1e0851b09428030f392",
        decision: Decision::NoOutputChange(
            "The eligibility probe cannot install a new base. It still verifies each fragment and retains the transport row total for unchanged history. A changed probe aborts before publication, as before.",
        ),
    },
    Pin {
        revision: 9,
        sources: "ac622c6f7d8d01e3c6feee08e54d98bc4158251ccf851d44e67ed029b33dc7e2",
        decision: Decision::NoOutputChange(
            "The public position page also asks the import inventory, on its own read snapshot, before it answers an empty page. The read writes nothing: imported rows, stored routes, checkpoints and packs are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "059bd88c1fb425312e1233ae02ff805bc430326b7491cef7073c0264f6df792f",
        decision: Decision::NoOutputChange(
            "A committed drive route takes its drive off the in-memory list of oversized drives, so the backfill reads it in its ordinary place again. The rows read, their projection, the stored route and the packs are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "f68445bac265ffc179536aa8c9179821c06fe555cacd8ed434237a0a91cb5c66",
        decision: Decision::NoOutputChange(
            "The per-pass backfill budget includes discarded batches after a successful single-drive retry. Only the point at which a pass pauses changes. Each completed route has the same positions and projection.",
        ),
    },
    Pin {
        revision: 9,
        sources: "c7083179ce2d57e11531ba097a8570077a23ccc0f4bad5fe404523b1cbdea2c8",
        decision: Decision::NoOutputChange(
            "An unchanged empty source session skips an unnecessary lifecycle write. The stored history, monotonic source watermarks, projected rows and pack format are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "fa902bc76a5f2bf4663349a87af3ee093de6f0a56080067769ac5e3d764adc7c",
        decision: Decision::NoOutputChange(
            "The collector reports the position count already returned by the lifecycle transaction. Removing the duplicate count leaves all stored rows and the published projection unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "6319768f4b6329767fcd909bfbe0038263c91feb18f046b39f120e1fed2fc178",
        decision: Decision::NoOutputChange(
            "The reopened pack check uses the surrounding layout for method calls. Only line breaks and trailing commas change. The verification and cleanup operations are identical.",
        ),
    },
    Pin {
        revision: 9,
        sources: "d0917ce13dcee5c6a31bd9c504f10e1b801169bd2be4732ea056fa893fd2a5c3",
        decision: Decision::NoOutputChange(
            "Checking for later journal revisions changes when a resumed sweep can take another turn. The live span and latest drive and charge checks still protect the same history and only superseded or unreferenced rows can be removed.",
        ),
    },
    Pin {
        revision: 9,
        sources: "4f113221ec7e1e1ae54404c0706751af81ad4083dfc74617cb54c06440bdf413",
        decision: Decision::NoOutputChange(
            "Only the compressed scratch file is released after successful handback decode. The working stage and published projection are identical.",
        ),
    },
    Pin {
        revision: 9,
        sources: "64b2648c5d69e04e6947fd5b3496a30e4ce5dd60ae93f958adb5eb29c004572d",
        decision: Decision::NoOutputChange(
            "Service and API diagnostics omit identifiers and private request data. The same source and stored rows are projected.",
        ),
    },
    Pin {
        revision: 9,
        sources: "bdfdc44d705188ba7c7c9eb38bec76591d91f50fa88590958c9bf2be195f5538",
        decision: Decision::NoOutputChange(
            "Only the pack space refusal message changes as the updates writer passes it to the caller. Successful rows, pack bytes, limits and publication order are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "4059d304ba665abf2960cf499adfa6f47ded353ab52a38463f0cef90cf882420",
        decision: Decision::NoOutputChange(
            "The seal of a restored window can keep a pending window's own row and still close the Hub's open sessions, as it does with no window. Only this host's window controller asks for it. The rows read from recorder history and their projection are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "1ec94443e0b4e9f352d16eb041a70ba05f8a060e1cbce6d6aa192370e30476cb",
        decision: Decision::NoOutputChange(
            "The check of a capture from an earlier recorder release now reports fixed reasons to the log. When a fold may run, and the rows it carries, are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "e1b116ce862f04c8f9cee8e35c52555242dff7a39174522560504517830ebf24",
        decision: Decision::NoOutputChange(
            "Verify capture identity, version bounds and the pinned import revision before folding an earlier capture. Preserve interruption recovery after publication. No change to projected rows or the wire format.",
        ),
    },
    Pin {
        revision: 9,
        sources: "9571a9001ddeddf205b2edec655c9668798f58083c085ad30d5ada47785c22ae",
        decision: Decision::NoOutputChange(
            "An import without a source checkpoint compares the stored drive routes with the positions it captured and drops those that differ in its own commit. The routes serve the public position pages and the track exports, so a dropped one leaves that track partly held or not held. The rows read from the recorder and their packs are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "2098aed7648f2cd29acb2ad20687d257fcff4c2c91b71e83c3a3333ea9ea8351",
        decision: Decision::NoOutputChange(
            "A drive route backfill now also stands aside when a refresh or an import invalidated routes of the same car after its snapshot. The new per-car marker is local metadata. Source projection, archive contents, sync packs and the checkpoint are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "34d7e1dc0b79f1fa7600c367a20720f332d9125e4eeb64ae6eb44c815c63bdd9",
        decision: Decision::NoOutputChange(
            "A fold or a resumed publication that lacks space now reports that reason. Three log lines lost a path or a raw error. Successful imports, projected rows, archive contents and packs are unchanged.",
        ),
    },
    Pin {
        revision: 9,
        sources: "2b356b0d923c21c724bd9ede74cee3122f10af3d7bc98a2a215710401f3b7c9a",
        decision: Decision::NoOutputChange(
            "A repeat import may hold more changed rows, in proportion to the source, and names its own working file limit. The rows, their order, the digests and the packs made from them are unchanged; only imports that failed before now finish.",
        ),
    },
    Pin {
        revision: 9,
        sources: "acd4c274014a87b7b0770b39e57abf6df497f76b4ccf5e36a6d8bc667b59c93a",
        decision: Decision::NoOutputChange(
            "Comment and lint-reason wording only: the frozen base record, the collection gaps functions and the readiness words are restated without the removed backlog and Mac app; no statement changes.",
        ),
    },
    Pin {
        revision: 9,
        sources: "baedeb11cdd85ea1cbe963cec04841272868ff19baf0c5f4e7098417003c45fe",
        decision: Decision::NoOutputChange(
            "A test build may lower some limits on the thread of one test (test_limit!): the floor of a repeat import's changed rows, the delta batch payload, the staged seam batch, the chunk ceiling and the pack bounds. Every other build reads the same constants as before, so rows, their order, digests and packs are unchanged.",
        ),
    },
];

/// Frozen: line `i` is the SHA-256 of `LEDGER[..=i]` (see [`ledger_chain`]).
/// A new entry appends its line in the same change; a recorded line never
/// changes. Editing any recorded entry, the newest included, fails here.
const LEDGER_CHAIN: &[&str] = &[
    "0ca9444b3e04af5ddb0c230e61e38a898236c6a84e6f3581a76f80bfec5b8436",
    "1c2f77049d8e0328f362176618c79f1c75a269fc79004d6e518ba2db0c0a3d43",
    "b87ce304cba2c2cab97ad9f8d4bcca50d4c58863e9f701a501b390d45da3652f",
    "db302dfee83a824ce404f5185f3e175e76441d9f316cceb817d4fffa7aab74fb",
    "dc8febffa157cce5ede92993861c04c911218a5e7dbcc3d79a1b9cc20460d40d",
    "ef17383be492bf187f28b9e8d2d59859b9e2dd30bf5b6a4fb4db9b8ff4a4dffe",
    "2f2efd55a30ca4967c1477cd9a903b72dfebb27c7513172391762c255751b924",
    "886de47c5439dee2bba00e486137c25ff38a12479ba05b9893cb90c0bb6a0ca6",
    "4a6282d199920a79b58ef0b9129c41c1a0f5ad0d9e8abd28cce223b3343b8087",
    "60749569d00a1cf089e7d36fc89de5f8393ca30502f9571eab9ca21826873ed6",
    "d0077432480ab046e7dfef30891884e6ab96935e0b1b421a46ef1b92ccbeaefa",
    "c65fb14723a85e0b703d23dae64afb28dac97599b06415e18568d23325604788",
    "6234574d066ad465c99a51d78a3e161cc6d8084532e1c7d8deaa074ded2397a6",
    "be4139a5a7c6abafef1d67f74bbd5ee825ead7eb7a6b41909e3d32debd0d0473",
    "e361be21af8dd027fd2e2d04cab89de40962c1ab2538651b2ecb21cf7d40b6e2",
    "2a932e8ed7bdd78ae22c415528a4c74e029c3a93654e5788064ea55e62423efd",
    "bc14fb6647dc88375baeb41556c2a473d9f715df5702365b68bce737bd83a518",
    "f8d8f2a34ce33099dac9bbcea7555c63d0e5601e47640f0468d55a3838957e0a",
    "870e5b02a3e1eb98a22d12053d8872a88c9c04c83412426bdc14995cea9afba1",
    "4f7c2f266be422f9b204253114211fdfccfd99c075ae5ec4fb08431c147d8970",
    "4f39c71df25b15a370406c7a049825168eabef46e46acb0184e5e2a51907ed11",
    "6d9e1a5dcaa7458f23dda8193a7f20268046aa84969b94783198751c49f4c6e9",
    "28e35f9b66fb7f35e4b023223b4d87ad0690f5c99024c94937f3d3862588cbcf",
    "a0e10f28f1fab90cb642caf246002410e0a560f897456d2ba8c418869c04e77b",
    "09afcbb42ad2e8dd6d3ffdfca938a47ffad071cd8ec6f8ecdd5e686cec129937",
    "73bb9c3ae399ae24c416f2f96dddaa818a07139d1ab2ae74d8a81548ae0df33a",
    "873b163830a2bd03bf46d833c72486e3dee775a89c52cd7fe00d7a2e5bf92e40",
    "c39bcfb3df24e680e2696bce248334d2e236e00cd873c53d4780a899195c390d",
    "c67e23e51082643ec332a14d5a6a0f5f9d224c5ac57ce8bfc77f919a8124ebda",
    "de07a0af834861a1fe979fff54d4dac2f6a6b30193c743a65a3457e745dac1d0",
    "3597d5d0250f70a3a671074b71359561aed2d52a281c3b77ce7cb92a72da9af2",
    "9d1604a336defa4d66935b87b019b18d5414a697c01c528b61c06742af5921be",
    "729e68aeb9972b250e75f2821256061350f9dd9c28ada9b2334d27c1f824796e",
    "0596c0a75d5fbc00fd1fe8501257a5a44bf7bddc6328dcd55880a782f43229e4",
    "da573140dae33e2c5079bc1ec0dd799c30132024417d68121fd634c28f85926d",
    "9dcce69b0c6ca39cf8b7d73d37c6e47b9a7a8202f8e8ffba068a9c443eb1b06f",
    "a71aa6669584432ad255e2ae4acf0d24d4a143953a6981bcce6ba9fbe05035fc",
    "1a49efc63ff7027a2562e1efe5663162069917464cbf58f2381a30638e472dcb",
    "0dbcc00c3ebe82ae09fcb810530dbaaf45d117954627e0a4d3f5f1c20c55ab8f",
    "6204a1c20ed8c8a0045bc8c761e46b0349ca0d73319ecbc1500e7b262196df99",
    "a747e88587524d66aedaf60e88d78c9f3a50a4ebdbbb7f5a9d4cde2ff1c7bdf2",
    "a2a55ef11745a9ce3b7db3fbf6a7ccbcf3771196688b7120270120f244436a86",
    "ad9da342ab1ed46b4cb8a460103486f23560fedecb510e1d4f93390595825d21",
    "ccb48dfd778173d9be8351b0b9660860d2e7a24dde3562909b220badc975308b",
    "52d766fff1fb5095865b918ab2534a04351db9beff0e70becc2733f63bd7793a",
    "6265255482c29338adaf28bf38e86b6d8277366070ccef3659524bd334a102eb",
    "a8600442730ea8e279bb23236f564645c6264da8963eb1acfb252a9f38eba115",
    "413c47b53baab1f52e1b373e88f220c9426d0766085d0624d388aa3b3828d3dc",
    "60f84e3cdcede987080ac39eb8e03fb9e72f3a34e7e8f23b165472b34f860be8",
    "394b4187292bbfe9e1c4b85e42cf0a8b01ef451305c8fc04c3d125122a6e40e7",
    "a2684406aa6320c2c3a66fa16e606c2f93dbb72f92b8dca3ff14286b18c6b7dd",
    "570c9a0d3ffd02d007a802174cb41d40e864a7bc85a51647bced7eaa66399294",
    "d8512171160afc5b974cb0c03a2e072985ad76ba68f594b1397313923b2d40ce",
    "56da4dca5b5283211192a533f71e11f1fa0d5fd4cbc4bf5998cca75a6628b413",
    "43c34ff8f7b1c1a4e5fe895ad35623465b5455f48493704df37dd207b93f97ea",
    "8049ad86a0e89db9c70e9f8eebd9d33c875064a5d60c8fbb8715d3c508390db8",
    "b21357a59a80156112274c67167cf9a405bfb575db0d4972dc23f903ae24249f",
    "ae95cb395491300f09c2d18454e3c39831b0af5938aa8ab39d74fffe2d8a9d6a",
    "b10d358b7e42b8f3ac4a665bb8c3bb377659051e6fddb2b9f2e952f25681d633",
    "eba950702c8286a50ebe7c9637a8bb605a75f2d15a8907de14551bdf867de79c",
    "c4ecdbbc806af75890ccc12361168dd9cdcb5cd9ef282fdaacb1845fd6f5e839",
    "5eaf67e86188f2a6c941eae2cde9ad2e1f2f60e7adba2a416bf96ac54993b083",
    "17202b0b41883eec49a57e9348b26a877f5d9f70d1ba7b41ba040a57e40700ef",
    "088257003a3acffc13c1a7e109cada4088820875a06e217242b38b853aa5397a",
    "fdb2de77fff1f534481f81ce05130f5b4e8f00521327d81af496c488c09b7db5",
    "0f38769d9eb92a8466569707da2318dcc7b8b9eac6c79afc18af297d1b3d346a",
    "31736ed9c7f8ca83b50b5e1998729f3628fcb3ae6d01e4389a8b6335d709e519",
    "81016f8000c054a84e4efb39d64097d7b98257b95e4a43d67811f63ff362375b",
    "4075e327165d1ce7c0ab6add1b4ececbf146458845e2b8eccd728b8a17b99103",
    "85eb6d10b71a780791cb259509cf807cf22f55506867a62be2627bd792806292",
    "4217fc54922e70919da194fb629d7307ff20426bfb9aa7f120ecf0300ac2e00c",
    "338478c7eabe6c19f950f2cb8f9053ed0824f4b7ec36a8553812e2a0d59e892d",
    "090266ffdb8ef551e3b8aaab7740c140fd409b3b248d54fb904fa9606fce1226",
    "2917d870fb0d98ca8bf500505782dd5af5fbd7fae2da1bff18ea1c1e5d2b3d82",
    "23f4510942fd3cd979f7ae9b5035136e8a98c0a7e6305a01f59253ebb27c483a",
    "92a1473e0ab80728d6e9a4a046d5851447124e252652c9545b3896b7869242c1",
    "f085ecd474a1a9ad68fe90f466bbf9e01ee08cc00313da94960f325da1bc6286",
    "63d3544951eb22f0925a2d9bd266b879288328f0d8afda1885e38f7916a810e5",
    "cae9cbb38895b2ee68ac04fed3b69e94c986286ebd734e4053f1c32a3bee621a",
    "3d1d9fc2d93f1e3420573ed7495abde88b8fed86faf6b4b313ed2917233dbcc0",
    "9664b04b654e43692cb1383d6a5a3a95882dacaf056a0b544360dcfab6fb9229",
    "26b3c35bf60acfe0e45e7ce2d74651b6be9c6e07591132dd60b1b197b8692a6d",
    "361c1ffe8be8b18c2530e0bccd321f2a817acb2d959110500ffe52cbf82f42e7",
    "0127d1231fdde0f1c4bca56c616f1514d4863d0f2fcfd8b8b1acf7b9bab81d07",
    "4fd37dccbc863281fb8c4cdc194b19036219359f2b12cc129fba76d4eae2449b",
    "1d1bfed384191a318a5a4dccc00405fba915347569f9674dcab02f8cfaf10397",
    "f5252a54cd6bef803ce8f7c72019bc0a6af5e8c8a047a04ccad6d9a58aa43eb6",
    "2d597bc4e8476428884316e3fd5d609969ce0fcb25d57a0a9297628af370de45",
    "118d60786a65ef0c8968c2d6f73d0614d36a3d1d6ead3f74c1e68bc738cde035",
    "1b0e49942153f60fb35ad8824481ab58650bc41a6cfa2c5be57689f340fbb2ea",
    "55fbd13994830b4792e22d11aec092116764e40d8bb804a66ea204f063b55aa3",
    "6c595c7fbde74aa2a4e0bb291c2594c36d16dfa3c4464eaac2015ecca0d3b158",
    "a5b37ef43a53ff99bf536692725a2a9e46214878082eace2e7f7ef779d000890",
    "7b036dcbf84dbbb2f47e3d33bf9e210f1309e94b9719a2152de332c0f7b61b7a",
    "f259e1e976134584eb679e77354a69baceb936c5a8f5a17b31b250678b3beb18",
    "f1bc53818be94d7e68f954cbab36ef54149e698ef9ce05f57bfb86f779fd4e73",
    "6916eb52232a2539f52e3d08460d119f7c20faef33f510042aa4f6ef8c194181",
    "a9916a597f75223b4cd7d6c71f2d435c325d1d2d32c84104e3f648578ece355b",
    "ab288d1b179629e618031d556135fb770a2bc34e49fd73fe366f3ce7e445ee16",
    "aa31e70ef93f4fce821ccf61ec24c727951b6d69e38e402669681040ca81f787",
    "1de86ed7ae9f2b9daba33b91c2f4ca54eee79c7a0e3736731b7da0e42de0d3d9",
    "e717ed47a6f4ea7adb1b47abe695788c14c31cd158e19d044dd9e812152d2074",
    "a68a25743bd84e67f0a1e59688115e82200a60f7f7246c34c49efa1acf630a52",
    "5874abf9f4b6f571387e9859d5d844b9e5dc60a3ef565ef6e365e30ede348db3",
    "784a1d1d4b7ce51456e0b65f00e4008a3d5802a68d49e3633796d40d71f51e6c",
    "c52016b43d40ca633e89cf7f8540a04bb6112e51051b4d4eb6935a77aefc106a",
    "46e9ed79626ef858dd57137ccd30e566d31cf687eb0361671855aae63ba05c01",
    "cba50375461daefa890a1910fb208b72fa99ea4ffcb152b77ea69d6d7660aa50",
    "db6d3f018fe840a169e4ff937d5109d2d71a0171103eb602b0670e9d72ecc785",
    "84d51a8857753892854dc363dd987ca10c862a287c99698398c22c941ab7f162",
    "62d22ccc46ff73f2f86a81e2dff95ebe54713b11e234e5baf5fe739af258a391",
    "9ea028917ea4af73af92ad64f1f9f10541177bd0b20910e2a24ad60306165f06",
    "1c815af7a755306cbd5ebc39602520b439ed881c21ddd2cc34c2f3d2f0009ff2",
    "aecdf9a3f4982744992f463ed543e10ba21a45ad693aa4a5efd4829afe354ea4",
    "a870272e491da3e15435c88c84631d1881d08bcc64a8e10d1184ad70855f3328",
    "526204695bcb0b70981a2502bf557464539637a4e6a0d041b86d6bf130815aad",
    "ea522744020537035d82d08257a49de1f31ca3d2b6275060d13019b25cf683c2",
    "492089f4195eb2e5c9093ca23162ff88fd3713e9bfbe8a17f5a0793140526c96",
    "7b55de5e2427c8ae802fee5abce93c7187d8e4bb1f9cd62623d6128e55f9175a",
    "98bc8929bb2daaa1dcb943b02247acb696c67737f8b2bb2fda1d44e5d9bc8623",
    "d953209761aa33e3a70fa7dd599635715b5b5e3d9f87887c304108ad1718c2e4",
    "707c04dbedc1798dcfc907f07c7c3b85ee4bce3994aacd54aea95ede290cafa2",
    "fa869996660fbf1ef66363302626e40303b2a6f82df5152321b111ce470bec00",
    "90bf254e659c2b9332bb80f5f0d101714c05fb669cd34b950809eb7e6165a310",
    "2325d61b80bc0c35a48d2cb9ed2511015dfcf2bd74aef38f3f7726cb2ba71159",
    "a5fcf457d9331872234f851f4e702a3f3aa5024af5efea2df1baa8b0b6aa1465",
    "6b39f3a8b5d374d568cdebc4d86b779e1d250216f57708047e9de1a7f014b344",
    "66cc6eb9926cafde014cabc73ece0fcc764634fa8c8868f58a9e08deb07f6657",
    "ab7a3c5a541001fe8338340f39388f1dbda1183f2bf0900cd64fd00e1ecc7a15",
    "a58b508ce640b3493a61e38a281ae16a1df8ba19acdfddd1387da4c19753ac3a",
    "50825315d329182cbeac0686b3a4b6bdc2b9d83e6f696d7076b905b8dc449f8e",
    "35955ec2080c5ff471db3f7e7996ff1a8ce8842c6d00453bf63bfe5f41215720",
    "93c321dd85d16ce99a0e9a76a0a36b100a9521beb870af909dbcc8d732af4bf1",
    "b999d5e61b8ba96486a843713b69c0540c057766c2743351a18bed8497503567",
    "e5d1e58a9f49d7435ecd3457622bb22fee841f7d013fffcc22667334121b923a",
    "244bd94866c826cdc4ed9175e2494f45cb374cdc1a5cc0b63a35d95786e2aa59",
    "281d5f95f430776aa827c161b2e4c3431eb15a9c7f643a68aa3519da705d464e",
    "6c1554ce0719a1dd97446fd115eb86d98e84d11fba6aaeb618a16e1dcf1bb65d",
    "8032343bae20a45a63d6f561d802b9bc438619cdff22107589c2bde741f2fd7c",
    "3f706402ad3b6946ccc6ff5d3db76024106aa66d65a23b1ae822eb2acad8a559",
    "9fbb63594b1c6d67e57e5abaf7bd49c96d8ac19a9aceafc6373621a6998fb241",
    "a5e44b1b01516fa7c9602116d364223b3ffb45c25ade48760e0f9b7e3c3b50f3",
    "1e5ca3d07c8705fa1b0ac4f95d27930dcef43780a0e2a4648c1e073e7bc7a7ea",
    "b478e7702001be7a490f4231f4727870f4e76bf8d71cb40907975f4da7864ec2",
    "846a1ee2585342f4b7ce642bce4d110540f4ef9681762b65141f12ffc2f56034",
];

const MINIMUM_REASON_CHARS: usize = 40;

/// The SHA-256 of each ledger prefix: entry `i` of the result covers
/// `ledger[..=i]`, every field and reason included.
fn ledger_chain(ledger: &[Pin]) -> Vec<String> {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    ledger
        .iter()
        .map(|pin| {
            let (kind, reason) = match pin.decision {
                Decision::Introduced => ("introduced", ""),
                Decision::Bumped => ("bumped", ""),
                Decision::NoOutputChange(reason) => ("no-output-change", reason),
            };
            hasher.update(format!("{}\0{}\0{kind}\0{reason}\n", pin.revision, pin.sources).as_bytes());
            hex::encode(hasher.clone().finalize())
        })
        .collect()
}

fn check_ledger(ledger: &[Pin], frozen: &[&str], revision: u32, digest: &str) -> Result<(), String> {
    let Some((first, rest)) = ledger.split_first() else {
        return Err("the ledger is empty".to_owned());
    };
    if first.decision != Decision::Introduced || first.revision != 1 {
        return Err("the first ledger entry introduces revision 1".to_owned());
    }
    let mut seen = BTreeSet::new();
    let mut previous = first;
    for pin in ledger {
        if pin.sources.len() != 64 || !pin.sources.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("ledger entry {:?} records no SHA-256 digest", pin.sources));
        }
        if !seen.insert(pin.sources) {
            return Err(format!("ledger records {} twice: append a new state only", pin.sources));
        }
    }
    for pin in rest {
        match pin.decision {
            Decision::Introduced => return Err("only the first ledger entry is Introduced".to_owned()),
            Decision::Bumped if pin.revision == previous.revision + 1 => {}
            Decision::Bumped => {
                return Err(format!("a Bumped entry moves the revision by one, not {} to {}", previous.revision, pin.revision));
            }
            Decision::NoOutputChange(reason) if pin.revision == previous.revision => {
                if reason.trim().chars().count() < MINIMUM_REASON_CHARS {
                    return Err(format!("NoOutputChange for {} needs a reviewed reason, not {reason:?}", pin.sources));
                }
            }
            Decision::NoOutputChange(_) => {
                return Err("a NoOutputChange entry keeps the revision; a new revision is Bumped".to_owned());
            }
        }
        previous = pin;
    }
    let chain = ledger_chain(ledger);
    if let Some(index) = frozen.iter().zip(&chain).position(|(frozen, actual)| frozen != actual) {
        return Err(format!(
            "LEDGER entry {index} or one before it differs from its frozen LEDGER_CHAIN line: a recorded entry is \
             frozen. Restore it and append a new entry instead"
        ));
    }
    if frozen.len() > ledger.len() {
        return Err("LEDGER_CHAIN freezes more entries than LEDGER holds: a recorded entry was removed".to_owned());
    }
    if frozen.len() < ledger.len() {
        return Err(format!("freeze the new LEDGER entries: append {:?} to LEDGER_CHAIN", &chain[frozen.len()..]));
    }
    if previous.revision != revision {
        return Err(format!(
            "HISTORY_PROJECTION_REVISION is {revision} but the ledger's last entry records revision {}",
            previous.revision
        ));
    }
    if previous.sources != digest {
        let next = revision + 1;
        return Err(format!(
            "the sources that shape published history changed (digest {digest}). Decide and append one LEDGER entry, \
             never edit one: if the history published for the same source rows can differ, set \
             HISTORY_PROJECTION_REVISION to {next} (every Hub rebuilds once) and append \
             Pin {{ revision: {next}, sources: \"{digest}\", decision: Decision::Bumped }}; otherwise append \
             Pin {{ revision: {revision}, sources: \"{digest}\", decision: Decision::NoOutputChange(\"why it cannot differ\") }}. \
             A Compute change that alters prepared months also moves tesatlas_compute::ALGORITHM_VERSION"
        ));
    }
    Ok(())
}

fn package_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn is_test_source(relative: &str) -> bool {
    let mut parts: Vec<&str> = relative.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    name == "tests.rs" || name.ends_with("_tests.rs") || parts.iter().any(|part| part.ends_with("tests"))
}

fn is_excluded(relative: &str) -> bool {
    EXCLUDED.iter().any(|(path, _)| {
        relative == *path || relative.strip_prefix(path).is_some_and(|rest| rest.starts_with('/'))
    })
}

/// The guarded sources, by package-relative path, sorted.
fn guarded_sources() -> Vec<String> {
    let root = package_root();
    let mut pending: Vec<PathBuf> = GUARDED_ROOTS.iter().map(|path| root.join(path)).collect();
    let mut files = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(std::fs::read_dir(&path).expect("guarded directory").map(|entry| entry.expect("entry").path()));
            continue;
        }
        let relative = path.strip_prefix(root).expect("inside the package").to_string_lossy().replace('\\', "/");
        if (relative.ends_with(".rs") || relative.ends_with(".sql")) && !is_test_source(&relative) && !is_excluded(&relative) {
            files.insert(relative);
        }
    }
    files.into_iter().collect()
}

/// The digest of the guarded sources, each read through `overlay` (the
/// identity outside tests of the guard itself). Line endings are normalised.
fn sources_digest(overlay: &dyn Fn(&str, String) -> String) -> String {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    for relative in guarded_sources() {
        let text = std::fs::read_to_string(package_root().join(&relative)).expect("guarded source").replace("\r\n", "\n");
        let text = overlay(&relative, text);
        hasher.update(relative.as_bytes());
        hasher.update([0]);
        hasher.update(text.as_bytes());
        hasher.update([0]);
    }
    hex::encode(hasher.finalize())
}

/// The crates of this repository the Hub builds with: workspace members and
/// path dependencies, as (Rust name, package-relative directory).
fn local_crates() -> Vec<(String, String)> {
    let root = package_root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("package manifest");
    let mut directories = BTreeSet::new();
    if let Some((_, workspace)) = manifest.split_once("[workspace]")
        && let Some((_, members)) = workspace.split_once("members")
        && let Some((_, list)) = members.split_once('[')
        && let Some((list, _)) = list.split_once(']')
    {
        directories.extend(list.split(',').map(|item| item.trim().trim_matches('"').to_owned()).filter(|item| !item.is_empty()));
    }
    for line in manifest.lines().filter(|line| line.contains('{')) {
        if let Some((_, rest)) = line.split_once("path = \"")
            && let Some((directory, _)) = rest.split_once('"')
            && directory != "."
        {
            directories.insert(directory.trim_end_matches('/').to_owned());
        }
    }
    directories
        .into_iter()
        .map(|directory| {
            let crate_manifest = std::fs::read_to_string(root.join(&directory).join("Cargo.toml")).expect("local crate manifest");
            let name = crate_manifest
                .lines()
                .find_map(|line| line.trim().strip_prefix("name = \""))
                .and_then(|rest| rest.split_once('"'))
                .map(|(name, _)| name.replace('-', "_"))
                .expect("local crate name");
            (name, directory)
        })
        .collect()
}

/// How a guarded source names crates: (name in the text, name in
/// [`DEPENDENCIES`]). Inside a local crate, `crate` is that crate's name.
fn crate_names(relative: &str, crates: &[(String, String)]) -> Vec<(String, String)> {
    let own = crates
        .iter()
        .find(|(_, directory)| relative.starts_with(&format!("{directory}/")))
        .map_or_else(|| "crate".to_owned(), |(name, _)| name.clone());
    std::iter::once(("crate".to_owned(), own))
        .chain(crates.iter().map(|(name, _)| (name.clone(), name.clone())))
        .collect()
}

/// The paths into `names` in `text`, use-trees expanded, cut to two
/// segments after the crate. A local crate named without `::` (an alias or
/// `extern crate`) records its bare name, so the whole crate is classified.
fn crate_paths(text: &str, names: &[(String, String)]) -> BTreeSet<String> {
    fn identifier(byte: Option<&u8>) -> bool {
        byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    }
    fn space(text: &[u8], mut at: usize) -> usize {
        while text.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at
    }
    fn tree(text: &[u8], mut at: usize, prefix: &[String], out: &mut BTreeSet<String>) -> usize {
        let mut path = prefix.to_vec();
        loop {
            at = space(text, at);
            if text.get(at) == Some(&b'{') {
                at += 1;
                loop {
                    at = space(text, at);
                    match text.get(at) {
                        Some(b'}') => return at + 1,
                        Some(b',') => at += 1,
                        None => return at,
                        Some(_) => {
                            let next = tree(text, at, &path, out);
                            if next == at {
                                return at;
                            }
                            at = next;
                        }
                    }
                }
            }
            let start = at;
            while identifier(text.get(at)) {
                at += 1;
            }
            if at == start {
                break;
            }
            path.push(String::from_utf8_lossy(&text[start..at]).into_owned());
            let after = space(text, at);
            if text[after..].starts_with(b"::") {
                at = after + 2;
                continue;
            }
            break;
        }
        if path.len() > prefix.len() && path.len() > 1 {
            out.insert(path.iter().take(3).cloned().collect::<Vec<_>>().join("::"));
        }
        let after = space(text, at);
        if text[after..].starts_with(b"as") && !identifier(text.get(after + 2)) {
            let mut end = space(text, after + 2);
            while identifier(text.get(end)) {
                end += 1;
            }
            return end;
        }
        at
    }
    let bytes = text.as_bytes();
    let mut out = BTreeSet::new();
    for (name, canonical) in names {
        let mut from = 0;
        while let Some(found) = text[from..].find(name.as_str()) {
            let at = from + found;
            from = at + name.len();
            if (at > 0 && identifier(bytes.get(at - 1))) || identifier(bytes.get(from)) {
                continue;
            }
            let after = space(bytes, from);
            if text[after..].starts_with("::") {
                from = after + 2;
                tree(bytes, from, std::slice::from_ref(canonical), &mut out);
            } else if name != "crate" {
                out.insert(canonical.clone());
            }
        }
    }
    out
}

fn coverage(path: &str) -> Option<Coverage> {
    DEPENDENCIES
        .iter()
        .filter(|(prefix, _)| path == *prefix || path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with("::")))
        .max_by_key(|(prefix, _)| prefix.len())
        .map(|(_, coverage)| *coverage)
}

/// I11: a change to any source that shapes published or physically captured
/// history needs a recorded decision before this passes.
#[test]
fn the_history_sources_are_pinned_to_the_projection_revision() {
    let digest = sources_digest(&|_, text| text);
    if let Err(problem) = check_ledger(LEDGER, LEDGER_CHAIN, HISTORY_PROJECTION_REVISION, &digest) {
        panic!("{problem}");
    }
}

/// The reviewer's case: an edit to physical capture (or to a materialisation
/// or pack writer) went unseen because the guard named a hand-picked list.
#[test]
fn an_edit_to_physical_capture_or_a_history_writer_changes_the_guarded_digest() {
    let plain = sources_digest(&|_, text| text);
    let guarded = guarded_sources();
    for path in [
        "src/import/source_db/reader/physical_capture.rs",
        "src/import/source_db/reader/position_checkpoint.rs",
        "src/import/source_db/reader/v2_rows.rs",
        "src/import/source_db/stage/kept_archive.rs",
        "src/import/source_db/importer/import_publication.rs",
        "src/sync/physical_delta_pack_v1.sql",
        "src/storage/db/migrations.rs",
        "src/storage/db/import_finalization/materialisation.rs",
        "src/storage/db/physical_v3_admission.rs",
        "src/sync/hub_pack/writer.rs",
        "src/sync/physical_fragments.rs",
        "src/sync/physical_publication.rs",
        "src/runtime/lifecycle/drive_and_charge.rs",
        "src/api/protocol.rs",
    ] {
        assert!(guarded.iter().any(|source| source == path), "{path} is guarded");
        let edited = sources_digest(&|relative, text| {
            if relative == path { text.replacen("53", "54", 1) + "\n// edited\n" } else { text }
        });
        assert_ne!(edited, plain, "an edit to {path} changes the guarded digest");
    }
    for path in ["src/import/source_db/reader/tests.rs", "src/import/source_db/importer/refresh_basis_tests.rs"] {
        assert!(!guarded.iter().any(|source| source == path), "{path} is a test");
    }
}

/// Every exclusion names an existing path under a root with a reason, and
/// every `crate::` path the guarded sources use is classified: a new
/// dependency outside the roots fails here until someone decides.
#[test]
fn every_exclusion_and_dependency_of_the_guarded_sources_is_reviewed() {
    let root = package_root();
    for (path, reason) in EXCLUDED {
        assert!(root.join(path).exists(), "excluded {path} exists");
        assert!(
            GUARDED_ROOTS.iter().any(|guarded| path.starts_with(&format!("{guarded}/"))),
            "excluded {path} lies under a guarded root"
        );
        assert!(!reason.trim().is_empty(), "{path} has a reason");
    }
    let guarded = guarded_sources();
    assert!(guarded.len() > 100, "the guarded set is derived from the roots: {}", guarded.len());
    let crates = local_crates();
    assert!(
        crates.iter().any(|(name, directory)| name == "tesatlas_compute" && directory == "compute"),
        "the local crates are read from the manifest: {crates:?}"
    );
    let mut unclassified = BTreeSet::new();
    let mut local_paths = BTreeSet::new();
    for relative in &guarded {
        let text = std::fs::read_to_string(root.join(relative)).expect("guarded source");
        for path in crate_paths(&text, &crate_names(relative, &crates)) {
            if !path.starts_with("crate::") {
                local_paths.insert(path.clone());
            }
            match coverage(&path) {
                Some(coverage) => {
                    if let Coverage::Guarded(targets) = coverage {
                        for target in targets {
                            assert!(
                                guarded.iter().any(|source| source == target || source.starts_with(&format!("{target}/"))),
                                "{path} resolves to {target}, which is guarded"
                            );
                        }
                    }
                }
                None => {
                    unclassified.insert(format!("{path} (in {relative})"));
                }
            }
        }
    }
    assert!(
        unclassified.is_empty(),
        "classify these crate paths in DEPENDENCIES (Guarded by a root, or Outside with why they shape no history): {unclassified:#?}"
    );
    assert!(
        local_paths.iter().any(|path| path.starts_with("tesatlas_compute::")),
        "the prepared month's Compute calls are seen: {local_paths:?}"
    );
    for (prefix, coverage) in DEPENDENCIES {
        if let Coverage::Outside(reason) = coverage {
            assert!(!reason.trim().is_empty(), "{prefix} has a reason");
        }
    }
}

#[test]
fn crate_paths_expand_use_trees() {
    let crates = vec![("tesatlas_compute".to_owned(), "compute".to_owned())];
    let paths = crate_paths(
        "use crate::{db::{self, HubStore}, hub_pack::Pack as P, geo::location::X};\n\
         let _ = crate::private_tempdir(); my_crate::ignored::path; crate::lifecycle::apply_sample(x);\n\
         pub(crate) fn f() {} use tesatlas_compute::{Drive, cleaner::clean};\n\
         let _ = tesatlas_compute::ALGORITHM_VERSION; not_tesatlas_compute::x; tesatlas_computed::y;",
        &crate_names("src/sync/prepared_map.rs", &crates),
    );
    let expected: BTreeSet<String> = [
        "crate::db::self", "crate::db::HubStore", "crate::hub_pack::Pack", "crate::geo::location",
        "crate::private_tempdir", "crate::lifecycle::apply_sample", "tesatlas_compute::Drive",
        "tesatlas_compute::cleaner::clean", "tesatlas_compute::ALGORITHM_VERSION",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(paths, expected);
    let aliased = crate_paths("use tesatlas_compute as compute;", &crate_names("src/sync/x.rs", &crates));
    assert_eq!(aliased, BTreeSet::from(["tesatlas_compute".to_owned()]), "an alias classifies the whole crate");
    let inside = crate_paths("use crate::{Error, check_cancelled};", &crate_names("compute/src/raster.rs", &crates));
    assert_eq!(
        inside,
        BTreeSet::from(["tesatlas_compute::Error".to_owned(), "tesatlas_compute::check_cancelled".to_owned()]),
        "a local crate's own crate:: paths are read under its name"
    );
    assert!(matches!(coverage("crate::geo::location"), Some(Coverage::Guarded(_))));
    assert!(matches!(coverage("crate::auth::credential_envelope"), Some(Coverage::Outside(_))));
    assert!(matches!(coverage("tesatlas_compute::Drive"), Some(Coverage::Guarded(["compute/src"]))));
    assert!(coverage("crate::geocoder").is_none());
    assert!(coverage("tesatlas_other::x").is_none(), "a new local crate fails until classified");
}

/// Checks `ledger` against a chain that freezes exactly its own entries, so
/// only the decision rules are under test.
fn check_rules(ledger: &[Pin], revision: u32, digest: &str) -> Result<(), String> {
    let chain = ledger_chain(ledger);
    let frozen: Vec<&str> = chain.iter().map(String::as_str).collect();
    check_ledger(ledger, &frozen, revision, digest)
}

fn leak(text: String) -> &'static str {
    text.leak()
}

#[test]
fn a_store_schema_bump_with_no_output_change_keeps_the_refresh_basis_and_archive() {
    use super::{projector_revision_for, refresh_basis_checkpoint};
    use crate::db::SCHEMA_VERSION;

    // Model the schema bump in the guard without changing the running store.
    let bumped = leak(sources_digest(&|relative, text| {
        if relative == "src/storage/db.rs" {
            text.replace(
                &format!("const SCHEMA_VERSION: i32 = {SCHEMA_VERSION};"),
                &format!("const SCHEMA_VERSION: i32 = {};", SCHEMA_VERSION + 1),
            )
        } else {
            text
        }
    }));
    let revision = HISTORY_PROJECTION_REVISION;
    assert!(check_ledger(LEDGER, LEDGER_CHAIN, revision, bumped).is_err(), "a schema bump needs a decision");
    let after_migration = |pin: Pin| {
        let mut ledger = LEDGER.to_vec();
        ledger.push(pin);
        assert_eq!(check_rules(&ledger, pin.revision, bumped), Ok(()));
        let mut checkpoint = refresh_basis_checkpoint(5, 1);
        checkpoint.basis.as_mut().unwrap().projector = projector_revision_for(pin.revision);
        checkpoint
    };

    assert_eq!(projector_revision_for(1), "projection-1/refresh-basis-2", "schema 85 key");
    let stored = refresh_basis_checkpoint(5, 1);
    let unchanged = after_migration(Pin {
        revision,
        sources: bumped,
        decision: Decision::NoOutputChange("Only the store version changed. No captured or published row changed."),
    });
    assert_eq!(unchanged, stored);
    assert!(unchanged.refresh_changes(&stored).unwrap().is_empty());
    assert_eq!(unchanged.reusable_change_count(&stored), Some(0));

    let changed = after_migration(Pin { revision: revision + 1, sources: bumped, decision: Decision::Bumped });
    assert_eq!(changed.refresh_changes(&stored), None);
    assert_eq!(changed.reusable_change_count(&stored), None);
}

/// Refreshing the pin alone is refused: a new state of the sources needs a
/// bump of exactly one or a reviewed no-output-change reason, and the
/// revision constant must agree with the last entry.
#[test]
fn the_ledger_takes_a_bump_or_a_reviewed_no_output_change_decision_only() {
    let (a, b) = (leak("a".repeat(64)), leak("b".repeat(64)));
    let reason = "only a comment changed; no statement or value differs";
    let pin = |revision, sources, decision| Pin { revision, sources, decision };
    let introduced = pin(1, a, Decision::Introduced);
    assert_eq!(check_rules(&[introduced], 1, a), Ok(()));
    assert!(check_rules(&[introduced], 1, b).is_err(), "changed sources need a new entry");
    assert!(check_rules(&[introduced], 2, a).is_err(), "a bump without an entry");
    assert_eq!(check_rules(&[introduced, pin(2, b, Decision::Bumped)], 2, b), Ok(()));
    assert!(check_rules(&[introduced, pin(2, b, Decision::Bumped)], 1, b).is_err(), "the constant was not bumped");
    assert!(check_rules(&[introduced, pin(1, b, Decision::Bumped)], 1, b).is_err(), "a bump moves the revision");
    assert!(check_rules(&[introduced, pin(3, b, Decision::Bumped)], 3, b).is_err(), "by one");
    assert_eq!(check_rules(&[introduced, pin(1, b, Decision::NoOutputChange(reason))], 1, b), Ok(()));
    assert!(check_rules(&[introduced, pin(1, b, Decision::NoOutputChange("ok"))], 1, b).is_err(), "a real reason");
    assert!(check_rules(&[introduced, pin(2, b, Decision::NoOutputChange(reason))], 2, b).is_err());
    assert!(check_rules(&[introduced, pin(1, a, Decision::NoOutputChange(reason))], 1, a).is_err(), "append only");
    assert!(check_rules(&[introduced, pin(1, b, Decision::Introduced)], 1, b).is_err());
    assert!(check_rules(&[pin(1, a, Decision::Bumped)], 1, a).is_err());
    assert!(check_rules(&[], 1, a).is_err());
    assert!(check_rules(&[pin(1, "short", Decision::Introduced)], 1, "short").is_err());

    let ledger = [introduced, pin(1, b, Decision::NoOutputChange(reason))];
    let chain = ledger_chain(&ledger);
    assert_eq!(chain.len(), 2);
    let unfrozen = check_ledger(&ledger, &[chain[0].as_str()], 1, b).expect_err("the new entry is frozen in the same change");
    assert!(unfrozen.contains("append"), "{unfrozen}");
    assert!(check_ledger(&ledger[..1], &[chain[0].as_str(), chain[1].as_str()], 1, a).is_err(), "a removed entry");
    let reworded = [introduced, pin(1, b, Decision::NoOutputChange("only whitespace changed; no statement or value differs"))];
    let problem = check_ledger(&reworded, &[chain[0].as_str(), chain[1].as_str()], 1, b).expect_err("a reworded reason");
    assert!(problem.contains("frozen"), "{problem}");
}

/// Reviewer, round 2: after an edit to physical capture, replacing a recorded
/// entry's digest with the new one (the pin-only edit) passed the one-entry
/// ledger. Every recorded entry is frozen now; only an appended, frozen
/// decision passes.
#[test]
fn a_pin_only_edit_of_a_recorded_ledger_entry_fails() {
    let capture = "src/import/source_db/reader/physical_capture.rs";
    let edited = leak(sources_digest(&|relative, text| {
        if relative == capture { text.replacen("53", "54", 1) + "\n// sample 1402\n" } else { text }
    }));
    assert_ne!(edited, sources_digest(&|_, text| text));
    let revision = HISTORY_PROJECTION_REVISION;
    assert!(check_ledger(LEDGER, LEDGER_CHAIN, revision, edited).is_err(), "the unchanged ledger refuses the edit");
    for index in 0..LEDGER.len() {
        let mut ledger = LEDGER.to_vec();
        ledger[index].sources = edited;
        let problem = check_ledger(&ledger, LEDGER_CHAIN, revision, edited).expect_err("a pin-only edit fails");
        assert!(problem.contains("frozen"), "entry {index}: {problem}");
    }
    let mut appended = LEDGER.to_vec();
    appended.push(Pin {
        revision,
        sources: edited,
        decision: Decision::NoOutputChange("reviewed: the edited sample keeps every published row and digest"),
    });
    assert!(check_ledger(&appended, LEDGER_CHAIN, revision, edited).is_err(), "an appended entry is frozen too");
    let chain = ledger_chain(&appended);
    let mut frozen = LEDGER_CHAIN.to_vec();
    frozen.push(&chain[LEDGER.len()]);
    assert_eq!(check_ledger(&appended, &frozen, revision, edited), Ok(()));
    let mut bumped = LEDGER.to_vec();
    bumped.push(Pin { revision: revision + 1, sources: edited, decision: Decision::Bumped });
    let chain = ledger_chain(&bumped);
    let mut frozen = LEDGER_CHAIN.to_vec();
    frozen.push(&chain[LEDGER.len()]);
    assert_eq!(check_ledger(&bumped, &frozen, revision + 1, edited), Ok(()));
}

/// Reviewer, round 2: a cleaner-only change in the Compute crate (the 10 m
/// low-speed drift minimum to 12 m) changes which segments a prepared month
/// keeps, and left the guarded digest unchanged. It now needs a decision.
#[test]
fn a_compute_cleaner_change_fails_without_a_ledger_entry() {
    let cleaner = "compute/src/cleaner.rs";
    assert!(guarded_sources().iter().any(|source| source == cleaner), "{cleaner} is guarded");
    let original = std::fs::read_to_string(package_root().join(cleaner)).expect("cleaner source");
    let minimum = "speed < 5) {\n            10.0\n";
    assert_eq!(original.matches(minimum).count(), 1, "the low-speed minimum is where the reviewer found it");
    let edited = sources_digest(&|relative, text| {
        if relative == cleaner { text.replacen(minimum, "speed < 5) {\n            12.0\n", 1) } else { text }
    });
    assert_ne!(edited, sources_digest(&|_, text| text), "a cleaner change moves the guarded digest");
    let problem = check_ledger(LEDGER, LEDGER_CHAIN, HISTORY_PROJECTION_REVISION, &edited).expect_err("needs a decision");
    assert!(problem.contains("append one LEDGER entry"), "{problem}");
}
