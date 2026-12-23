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
    use crate::config::{ConfigError, HubConfig};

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

    #[test]
    fn a_mistake_beside_a_history_table_is_not_called_an_unknown_field() {
        let base = "data_dir = '/fictional/hub'\nbind = '127.0.0.1:21447'\n[history]\nprobe_interval_seconds = 15\n";
        let refused = |rest: &str| {
            HubConfig::from_exact_bytes(format!("{base}{rest}").as_bytes()).expect_err("invalid configuration")
        };
        let quoted_number = refused("[backup]\ninterval_hours = '24'\n");
        assert!(matches!(quoted_number, ConfigError::Parse(_)), "{quoted_number}");
        assert!(quoted_number.to_string().contains("at line 6"), "{quoted_number}");
        let unknown = refused("[no_such_table]\nkey = 1\n");
        assert!(matches!(unknown, ConfigError::UnknownTopLevelField(_)), "{unknown}");
    }
}
