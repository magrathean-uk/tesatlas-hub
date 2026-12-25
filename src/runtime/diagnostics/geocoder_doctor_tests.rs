// SPDX-License-Identifier: AGPL-3.0-only

// C7 part C doctor test (spec section 7.5, C7 T73): the `collector.geocoder`
// member. Temporary stores, hand-written records, no network. The member is
// checked through `inspect_hub` with a record that is far from its boundary,
// and at fixed evaluation times through `geocoder_diagnostics`, which takes the
// time explicitly.

use super::{doctor_config, *};
use serde_json::{Value, json};

/// The record of C7 T73 (b): two refusals of the public host.
fn public_record(since_ms: i64, until_ms: i64) -> String {
    format!(
        r#"{{"v":1,"endpoint":"https://nominatim.openstreetmap.org:443/","host":"nominatim.openstreetmap.org","status":429,"refusals":2,"since_ms":{since_ms},"until_ms":{until_ms}}}"#
    )
}

/// The queue of a store without jobs.
fn no_lookups() -> Value {
    json!({"waiting": 0, "retrying": 0, "closedWithoutAddress": 0, "lastError": null})
}

fn geocoder_member(report: &HubDoctorReport) -> Value {
    serde_json::to_value(&report.collector.geocoder).expect("JSON")
}

#[test]
fn c7_t73_doctor() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let init_only = "interval_seconds = 0";
    // DEC-246: the default configuration has address lookup off and no provider.
    let default_config = doctor_config(temporary.path(), init_only, "");
    let member = geocoder_member(&inspect_hub(&store, &default_config).expect("doctor report"));
    assert_eq!(member["enabled"], json!(false));
    assert_eq!(member["state"], json!("off"));
    assert_eq!(member["endpointHost"], Value::Null);
    let public_config = doctor_config(
        temporary.path(),
        init_only,
        "[geocoder]\nenabled = true\nendpoint = \"https://nominatim.openstreetmap.org/\"\n",
    );

    // (a) The public host, turned on by the owner, and no record.
    let plain = inspect_hub(&store, &public_config).expect("doctor report");
    assert_eq!(
        geocoder_member(&plain),
        json!({
            "enabled": true,
            "endpointHost": "nominatim.openstreetmap.org",
            "publicHost": true,
            "policyUrl": "https://operations.osmfoundation.org/policies/nominatim/",
            "state": "on",
            "refusedStatus": null,
            "refusals": null,
            "backingOffSinceMs": null,
            "retryAtMs": null,
            "lookups": no_lookups(),
        })
    );
    let whole = serde_json::to_value(&plain).expect("JSON");
    assert_eq!(whole["collector"]["geocoderEnabled"], json!(true));
    assert_eq!(whole["collector"]["geocoder"], geocoder_member(&plain));
    assert_eq!(stored(&store), None);

    // (b) A record for the public host that ends an hour from now.
    let now = diagnostic_epoch_ms();
    let written = public_record(now - 60_000, now + 3_600_000);
    store
        .set_geocoder_provider_state(Some(&written))
        .expect("record");
    let refused = inspect_hub(&store, &public_config).expect("doctor report");
    assert_eq!(
        geocoder_member(&refused),
        json!({
            "enabled": true,
            "endpointHost": "nominatim.openstreetmap.org",
            "publicHost": true,
            "policyUrl": "https://operations.osmfoundation.org/policies/nominatim/",
            "state": "backingOff",
            "refusedStatus": 429,
            "refusals": 2,
            "backingOffSinceMs": now - 60_000,
            "retryAtMs": now + 3_600_000,
            "lookups": no_lookups(),
        })
    );
    // The back-off changes neither the success of the report, nor its checks,
    // nor the collector's readiness.
    assert_eq!(refused.status, plain.status);
    assert_eq!(refused.checks, plain.checks);
    assert_eq!(refused.collector.readiness, plain.collector.readiness);
    assert_eq!(
        refused.collector.readiness_detail,
        plain.collector.readiness_detail
    );
    assert_eq!(
        refused.collector.collection_attention,
        plain.collector.collection_attention
    );
    assert_eq!(stored(&store).as_deref(), Some(written.as_str()));

    // (c) The same record with lookups switched off.
    let off = doctor_config(
        temporary.path(),
        init_only,
        "[geocoder]\nenabled = false\nendpoint = \"https://nominatim.openstreetmap.org/\"\n",
    );
    let report = inspect_hub(&store, &off).expect("doctor report");
    let member = geocoder_member(&report);
    assert_eq!(member["state"], json!("off"));
    assert_eq!(member["enabled"], json!(false));
    assert_eq!(member["endpointHost"], json!("nominatim.openstreetmap.org"));
    assert_eq!(member["refusedStatus"], json!(429));
    assert_eq!(member["refusals"], json!(2));
    assert_eq!(member["backingOffSinceMs"], json!(now - 60_000));
    assert_eq!(member["retryAtMs"], json!(now + 3_600_000));
    assert_eq!(report.status, plain.status);
    assert_eq!(stored(&store).as_deref(), Some(written.as_str()));

    // (d) Another endpoint is not paused by the public host's record.
    let other = doctor_config(
        temporary.path(),
        init_only,
        "[geocoder]\nenabled = true\nendpoint = \"https://geo.example.test/\"\n",
    );
    let report = inspect_hub(&store, &other).expect("doctor report");
    assert_eq!(
        geocoder_member(&report),
        json!({
            "enabled": true,
            "endpointHost": "geo.example.test",
            "publicHost": false,
            "policyUrl": null,
            "state": "on",
            "refusedStatus": null,
            "refusals": null,
            "backingOffSinceMs": null,
            "retryAtMs": null,
            "lookups": no_lookups(),
        })
    );
    assert_eq!(report.status, plain.status);
    assert_eq!(stored(&store).as_deref(), Some(written.as_str()));

    // The exact boundaries at fixed evaluation times: the pause is in force one
    // millisecond before its end, and not at its end, when the record is still
    // shown; a pause longer than 24 h past the time counts as damaged.
    let fixed = 1_000_000;
    for (until_ms, at_ms, state) in [
        (fixed + 1, fixed, "backingOff"),
        (fixed, fixed, "on"),
        (fixed + 86_400_000, fixed, "backingOff"),
        (fixed + 86_400_001, fixed, "on"),
    ] {
        let text = public_record(fixed - 60_000, until_ms);
        store
            .set_geocoder_provider_state(Some(&text))
            .expect("record");
        let member = geocoder_diagnostics(&store, &public_config, at_ms);
        assert_eq!(member.state, state, "until {until_ms} at {at_ms}");
        assert_eq!(member.retry_at_ms, Some(until_ms));
        assert_eq!(stored(&store).as_deref(), Some(text.as_str()));
    }
    // An invalid record shows as no record.
    store
        .set_geocoder_provider_state(Some("not json"))
        .expect("record");
    let member = geocoder_diagnostics(&store, &public_config, fixed);
    assert_eq!((member.state.as_str(), member.refusals), ("on", None));
    assert_eq!(stored(&store).as_deref(), Some("not json"));
}

/// The stored provider-state text.
fn stored(store: &HubStore) -> Option<String> {
    store.geocoder_provider_state().expect("the row reads")
}

#[test]
fn doctor_counts_address_lookups_without_naming_any() {
    use crate::db::{SourceDescriptor, VehicleDescriptor};

    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let config = doctor_config(temporary.path(), "interval_seconds = 0", "");
    let lookups = |store: &HubStore| {
        geocoder_member(&inspect_hub(store, &config).expect("doctor report"))["lookups"].clone()
    };
    assert_eq!(
        lookups(&store),
        json!({"waiting": 0, "retrying": 0, "closedWithoutAddress": 0, "lastError": null})
    );

    let source = store
        .register_source(&SourceDescriptor::new("test", "geocoder-doctor"), 1_000)
        .expect("source");
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "vehicle"), 1_000)
        .expect("vehicle")
        .vehicle_id
        .to_string();
    let database = store.open().expect("database");
    for (table, id_column, json_column, id, json) in [
        ("materialised_drives", "drive_id", "drive_json", 1, r#"{}"#),
        ("materialised_drives", "drive_id", "drive_json", 2, r#"{"start_address":"Synthetic Street"}"#),
        ("materialised_charges", "charge_id", "charge_json", 1, r#"{"address":null}"#),
        ("materialised_charges", "charge_id", "charge_json", 2, r#"{"address":"Synthetic Square"}"#),
    ] {
        database
            .execute(
                &format!("INSERT INTO {table}(vehicle_id, {id_column}, car_id, {json_column}) VALUES (?1, ?2, 1, ?3)"),
                rusqlite::params![vehicle, id, json],
            )
            .expect("row");
    }
    // Of the two jobs in 'retry', the one that failed last (at 2 000 000) is due
    // long before the other one.
    for (target_type, id, field, status, attempts, next_attempt_ms, error) in [
        ("drive", 1, "start_address", "pending", 0, 0, None),
        ("drive", 1, "end_address", "pending", 0, 0, None),
        ("drive", 3, "start_address", "running", 1, 0, None),
        ("drive", 3, "end_address", "retry", 10, 6_120_000, Some("geocoder request timed out")),
        ("drive", 4, "start_address", "retry", 1, 2_010_000, Some("geocoder returned HTTP status 500")),
        // Claimed again after its tenth failure, at 3 000 000: the claim has
        // raised `attempts` to 11. This failure is now the most recent one.
        ("drive", 4, "end_address", "running", 11, 8_120_000, Some("geocoder request timed out")),
        ("drive", 2, "start_address", "complete", 1, 0, None),
        ("drive", 2, "end_address", "complete", 1, 0, None),
        ("charge", 1, "address", "complete", 1, 0, None),
        ("charge", 2, "address", "complete", 1, 0, None),
    ] {
        database
            .execute(
                "INSERT INTO address_enrichment_jobs(
                    job_key, vehicle_id, target_type, target_id, field, latitude,
                    longitude, status, attempts, next_attempt_ms, lease_until_ms, last_error
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 12.5, 34.5, ?6, ?7, ?8, 0, ?9)",
                rusqlite::params![
                    format!("{target_type}:{id}:{field}"),
                    vehicle, target_type, id, field, status, attempts, next_attempt_ms, error
                ],
            )
            .expect("job");
    }
    drop(database);

    let found = lookups(&store);
    assert_eq!(
        found,
        json!({"waiting": 3, "retrying": 3, "closedWithoutAddress": 2, "lastError": "timeout"})
    );
    let report = inspect_hub(&store, &config).expect("doctor report");
    let text = serde_json::to_string(&report.collector.geocoder).expect("JSON");
    for private in ["12.5", "34.5", "Synthetic", vehicle.as_str()] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}
