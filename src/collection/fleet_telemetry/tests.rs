// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

const VIN: &str = "5YJ3E1EA7KF000001";
const T0: i64 = 1_800_000_000_000;

/// A stored state whose speed is five seconds older than its newest signal.
fn state() -> Value {
    json!({
        "version": 2,
        "vin": VIN,
        "owner_data": {"vin": VIN, "drive_state": {"speed": 30.0, "heading": 90}},
        "field_watermarks": {"vehiclespeed": T0 - 5_000, "heading": T0},
        "pack_voltage": null,
        "pack_current": null,
        "ac_power": null,
        "dc_power": null,
        "connection_id": null,
        "connection_boundary_ms": null,
        "created_at_ms": T0,
    })
}

fn owner(state: &Value) -> Map<String, Value> {
    crate::owner_api::allowlisted_provider_response_v1(&json!({"response": state["owner_data"]}))
        .expect("stored response")
}

fn clocks(state: &Value) -> Option<BTreeMap<String, i64>> {
    retained_clocks(&serde_json::to_vec(state).unwrap(), &owner(&self::state()), T0)
}

#[test]
fn each_field_keeps_the_time_of_its_own_signal() {
    let expected = BTreeMap::from([("speed".to_owned(), T0 - 5_000), ("heading".to_owned(), T0)]);
    assert_eq!(clocks(&state()), Some(expected));

    // A connection that ended after the speed leaves no time for it.
    let mut ended = state();
    ended["connection_boundary_ms"] = json!(T0 - 1_000);
    assert_eq!(clocks(&ended), Some(BTreeMap::from([("heading".to_owned(), T0)])));
}

#[test]
fn a_state_that_did_not_produce_the_row_gives_no_times() {
    assert_eq!(retained_clocks(b"{}", &owner(&state()), T0), None);
    for (key, value) in [
        ("version", json!(1)),
        ("vin", json!("5YJ3E1EA7KF000002")),
        ("created_at_ms", json!(T0 + 1)),
        ("field_watermarks", json!({"heading": 1})),
        ("owner_data", json!({"vin": VIN, "drive_state": {"speed": 15.0, "heading": 90}})),
    ] {
        let mut other = state();
        other[key] = value;
        assert_eq!(clocks(&other), None, "{key}");
    }
}
