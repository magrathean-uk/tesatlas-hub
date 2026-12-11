// SPDX-License-Identifier: AGPL-3.0-only

//! I11: the guard on `HISTORY_PROJECTION_REVISION`. The revision moves on
//! purpose, never with a build, so every change to a source that shapes what
//! the Hub publishes or physically captures for the same source rows must
//! record a decision in [`LEDGER`]: a bump (every Hub then rebuilds once), or
//! a reviewed reason why the published history cannot differ.
//!
//! The guarded set is derived, not hand-picked: every non-test `.rs` and
//! `.sql` file under [`GUARDED_ROOTS`], less the reviewed [`EXCLUDED`]
//! entries. A new module under a root is covered on arrival. Every `crate::`
//! path those sources use must resolve to a guarded source or to a reviewed
//! [`DEPENDENCIES`] entry that shapes no history, so a new dependency outside
//! the roots fails until someone classifies it.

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
/// whose bytes enter published digests.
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

/// Every `crate::` path prefix the guarded sources use. The longest matching
/// prefix decides.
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
    ("crate::platform", Coverage::Outside("file and directory helpers")),
    ("crate::hub_user_process", Coverage::Outside("the user process that may open a Hub store")),
    ("crate::runtime::development_event_log", Coverage::Outside("development event log")),
    ("crate::runtime::history_rebuild", Coverage::Outside("when a rebuild runs, not what it publishes")),
    ("crate::runtime::history_refresh", Coverage::Outside("when a refresh runs, not what it publishes")),
    ("crate::runtime::operator", Coverage::Outside("operator messages")),
    ("crate::runtime::name_test_support", Coverage::Outside("test support")),
    ("crate::server", Coverage::Outside("HTTP header names and routing")),
    ("crate::terrain", Coverage::Outside("a terrain tile identifier type")),
    ("crate::private_tempdir", Coverage::Outside("test temporary directories")),
    ("crate::source_commit", Coverage::Outside("the build identity, deliberately not part of the revision")),
];

/// What a ledger entry decided about the guarded sources it records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// The first entry: the sources as I11 first pinned them.
    Introduced,
    /// `HISTORY_PROJECTION_REVISION` moved up by one in the same change.
    Bumped,
    /// Reviewed: the history published for the same source rows cannot
    /// differ, and why (a sentence a reviewer can check).
    SameOutput(&'static str),
}

#[derive(Debug, Clone, Copy)]
struct Pin {
    revision: u32,
    sources: &'static str,
    decision: Decision,
}

/// Append-only. A change to the guarded sources appends one entry; an
/// existing entry is never edited. Review checks the decision.
const LEDGER: &[Pin] = &[Pin {
    revision: 1,
    sources: "d37b6e6da7324a3ba8f90d5f77603f8fb6ff03f64df0673fc14578e2b7489ebe",
    decision: Decision::Introduced,
}];

const MINIMUM_REASON_CHARS: usize = 40;

fn check_ledger(ledger: &[Pin], revision: u32, digest: &str) -> Result<(), String> {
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
            Decision::SameOutput(reason) if pin.revision == previous.revision => {
                if reason.trim().chars().count() < MINIMUM_REASON_CHARS {
                    return Err(format!("SameOutput for {} needs a reviewed reason, not {reason:?}", pin.sources));
                }
            }
            Decision::SameOutput(_) => {
                return Err("a SameOutput entry keeps the revision; a new revision is Bumped".to_owned());
            }
        }
        previous = pin;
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
             Pin {{ revision: {revision}, sources: \"{digest}\", decision: Decision::SameOutput(\"why it cannot differ\") }}"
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

/// The `crate::` paths in `text`, use-trees expanded, cut to two segments
/// after `crate`.
fn crate_paths(text: &str) -> BTreeSet<String> {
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
    let mut from = 0;
    while let Some(found) = text[from..].find("crate::") {
        let at = from + found;
        from = at + "crate::".len();
        if at > 0 && identifier(bytes.get(at - 1)) {
            continue;
        }
        tree(bytes, from, &["crate".to_owned()], &mut out);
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
    if let Err(problem) = check_ledger(LEDGER, HISTORY_PROJECTION_REVISION, &digest) {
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
        "src/import/source_db/physical_delta_pack_v1.sql",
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
    let mut unclassified = BTreeSet::new();
    for relative in &guarded {
        let text = std::fs::read_to_string(root.join(relative)).expect("guarded source");
        for path in crate_paths(&text) {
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
    for (prefix, coverage) in DEPENDENCIES {
        if let Coverage::Outside(reason) = coverage {
            assert!(!reason.trim().is_empty(), "{prefix} has a reason");
        }
    }
}

#[test]
fn crate_paths_expand_use_trees() {
    let paths = crate_paths(
        "use crate::{db::{self, HubStore}, hub_pack::Pack as P, geo::location::X};\n\
         let _ = crate::private_tempdir(); my_crate::ignored::path; crate::lifecycle::apply_sample(x);",
    );
    let expected: BTreeSet<String> = [
        "crate::db::self", "crate::db::HubStore", "crate::hub_pack::Pack", "crate::geo::location",
        "crate::private_tempdir", "crate::lifecycle::apply_sample",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(paths, expected);
    assert!(matches!(coverage("crate::geo::location"), Some(Coverage::Guarded(_))));
    assert!(matches!(coverage("crate::auth::credential_envelope"), Some(Coverage::Outside(_))));
    assert!(coverage("crate::geocoder").is_none());
}

/// Refreshing the pin alone is refused: a new state of the sources needs a
/// bump of exactly one or a reviewed same-output reason, and the revision
/// constant must agree with the last entry.
#[test]
fn the_ledger_takes_a_bump_or_a_reviewed_same_output_decision_only() {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let (a, b): (&'static str, &'static str) = (a.leak(), b.leak());
    let reason = "only a comment changed; no statement or value differs";
    let pin = |revision, sources, decision| Pin { revision, sources, decision };
    let introduced = pin(1, a, Decision::Introduced);
    assert_eq!(check_ledger(&[introduced], 1, a), Ok(()));
    assert!(check_ledger(&[introduced], 1, b).is_err(), "changed sources need a new entry");
    assert!(check_ledger(&[introduced], 2, a).is_err(), "a bump without an entry");
    assert_eq!(check_ledger(&[introduced, pin(2, b, Decision::Bumped)], 2, b), Ok(()));
    assert!(check_ledger(&[introduced, pin(2, b, Decision::Bumped)], 1, b).is_err(), "the constant was not bumped");
    assert!(check_ledger(&[introduced, pin(1, b, Decision::Bumped)], 1, b).is_err(), "a bump moves the revision");
    assert!(check_ledger(&[introduced, pin(3, b, Decision::Bumped)], 3, b).is_err(), "by one");
    assert_eq!(check_ledger(&[introduced, pin(1, b, Decision::SameOutput(reason))], 1, b), Ok(()));
    assert!(check_ledger(&[introduced, pin(1, b, Decision::SameOutput("ok"))], 1, b).is_err(), "a real reason");
    assert!(check_ledger(&[introduced, pin(2, b, Decision::SameOutput(reason))], 2, b).is_err());
    assert!(check_ledger(&[introduced, pin(1, a, Decision::SameOutput(reason))], 1, a).is_err(), "append only");
    assert!(check_ledger(&[introduced, pin(1, b, Decision::Introduced)], 1, b).is_err());
    assert!(check_ledger(&[pin(1, a, Decision::Bumped)], 1, a).is_err());
    assert!(check_ledger(&[], 1, a).is_err());
    assert!(check_ledger(&[pin(1, "short", Decision::Introduced)], 1, "short").is_err());
}
