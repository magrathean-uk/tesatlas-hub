// SPDX-License-Identifier: AGPL-3.0-only

//! The import table under its earlier name (part N1). Synthetic data only.

use super::*;

const EARLIER_TABLE: &str = crate::runtime::legacy_names::DEPRECATED_CONFIG_TABLE_IMPORT_SOURCE;

fn earlier_table_text(table: &str) -> String {
    format!(
        r#"data_dir = "/fictional/hub"
bind = "127.0.0.1:21447"
[{table}]
source_url = "postgresql://reader@source.example/sourcedb"
source_key = "home-source"
page_size = 500
[{table}.current]
source_url = "postgresql://reader@source.example/sourcedb"
source_key = "home-source"
vehicle_id = "20000000-0000-4000-8000-000000000001"
car_id = 42
password_file = "/fictional/hub/source-password"
"#
    )
}

#[test]
fn deprecated_alias_import_table_loads_as_the_current_table() {
    let (earlier, earlier_digest) =
        HubConfig::from_exact_bytes(earlier_table_text(EARLIER_TABLE).as_bytes()).unwrap();
    let current_text = earlier_table_text("import_source");
    let (current, current_digest) = HubConfig::from_exact_bytes(current_text.as_bytes()).unwrap();
    assert_eq!(
        format!("{:?}", earlier.import_source),
        format!("{:?}", current.import_source)
    );
    assert_eq!(earlier.import_source.page_size, 500);
    assert_eq!(
        earlier.import_source.current.as_ref().unwrap().car_id,
        42
    );
    // The digest identifies the bytes as written, not the rewritten text.
    assert_ne!(earlier_digest, current_digest);
}

#[test]
fn deprecated_alias_import_table_with_the_current_table_is_refused() {
    let earlier = format!(
        "data_dir = \"/fictional/hub\"\nbind = \"127.0.0.1:21447\"\n[{EARLIER_TABLE}]\nsource_key = \"home-source\"\n"
    );
    let text = format!("{earlier}[import_source]\nsource_key = \"other\"\n");
    let error = HubConfig::from_exact_bytes(text.as_bytes())
        .unwrap_err()
        .to_string();
    assert!(error.contains("keep only [import_source]"), "{error}");
}

#[test]
fn deprecated_alias_import_table_still_refuses_unknown_keys_and_tables() {
    let text = earlier_table_text(EARLIER_TABLE).replace("page_size = 500", "unlisted_key = 1");
    assert!(HubConfig::from_exact_bytes(text.as_bytes()).is_err());
    let text = format!("{}[unlisted_import_shape]\nenabled = true\n", earlier_table_text(EARLIER_TABLE));
    let error = HubConfig::from_exact_bytes(text.as_bytes())
        .unwrap_err()
        .to_string();
    assert!(error.contains("Import settings are in [import_source]"), "{error}");
}
