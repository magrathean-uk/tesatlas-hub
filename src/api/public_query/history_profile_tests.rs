// SPDX-License-Identifier: AGPL-3.0-only

//! C6 Part C2 spec tests over the committed `hub-http-v1@1.3.0` profile files
//! (C6 ST-S46, C6 ST-S47, C6 ST-S50, with the profile half of C6 ST-S54 in the
//! server tests). Test ids carry their unit prefix (C6 R65). The expected
//! tables are written out here from C6 R47 to R49 and R58, so the profile
//! builder cannot agree with itself. The published 1.2.0 files are only read.

use std::path::PathBuf;

use serde_json::Value;

use super::history_serialisers::{PAIRS, schema_allows};

pub(crate) fn profile_file(minor: &str, name: &str) -> PathBuf {
    PathBuf::from(format!(
        "{}/protocol/profiles/hub-http-v1/{minor}/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
}

pub(crate) fn profile_document(minor: &str, name: &str) -> Value {
    let text = std::fs::read_to_string(profile_file(minor, name))
        .unwrap_or_else(|error| panic!("committed hub-http-v1@{minor} {name}: {error}"));
    serde_json::from_str(&text).expect("profile document JSON")
}

/// The problems of one served item against one minor's item definition: empty
/// when it is valid, and a label per missing required key otherwise.
pub(crate) fn item_problems(minor: &str, item: &str, body: &Value) -> Vec<String> {
    let schema = profile_document(minor, "resources.schema.json");
    let defs = &schema["$defs"];
    if schema_allows(defs, &defs[item], body) {
        return Vec::new();
    }
    vec![format!("{item} is not valid against hub-http-v1@{minor}")]
}

/// The 33 history renames of C6 R58 (a): item, 1.2.0 key (the alias), new key.
pub(crate) fn history_pairs() -> [(&'static str, &'static str, &'static str); 33] {
    PAIRS
}
