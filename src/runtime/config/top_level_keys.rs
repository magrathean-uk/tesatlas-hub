// SPDX-License-Identifier: AGPL-3.0-only

//! The keys a configuration file may hold at its top level, so that a parse
//! error is called an unknown table only when the file really has one.

/// Every field of [`super::HubConfig`], in its order; a test compares the two.
const TOP_LEVEL_KEYS: [&str; 11] = [
    "data_dir",
    "bind",
    "tls",
    "collector",
    "geocoder",
    "import_source",
    "terrain",
    "http",
    "pairing",
    "backup",
    "history",
];

/// Whether `source` is a TOML document with a top-level key no Hub reads.
/// Malformed TOML has none: it keeps its ordinary parse error.
pub(super) fn has_unknown_key(source: &str) -> bool {
    source
        .parse::<toml::Table>()
        .is_ok_and(|root| root.keys().any(|key| !TOP_LEVEL_KEYS.contains(&key.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::HubConfig;

    #[test]
    fn the_known_top_level_keys_are_the_configuration_fields() {
        let error = serde_json::from_value::<HubConfig>(serde_json::json!({ "no_such_table": 1 }))
            .expect_err("an unknown field")
            .to_string();
        // serde names the refused key first, then every field in order.
        let named: Vec<&str> = error.split('`').skip(1).step_by(2).collect();
        assert_eq!(named.first(), Some(&"no_such_table"), "{error}");
        assert_eq!(named[1..], TOP_LEVEL_KEYS, "{error}");
    }
}
