// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use crate::{
    current_state::build_stored_vehicle_summary,
    db::{CurrentVehicleRows, ObservationRecord},
    protocol::Sha256Digest,
};
use uuid::Uuid;

const VIN: &str = "5YJ3E1EA7KF000001";
const OTHER_VIN: &str = "5YJ3E1EA7KF000002";
const T0: i64 = 1_800_000_000_000;

/// A stored state whose speed was measured five seconds before its heading.
fn stored_state() -> Value {
    json!({
        "version": 2,
        "vin": VIN,
        "owner_data": {
            "vin": VIN,
            "state": "online",
            "created_at": T0 + 5_000,
            "drive_state": {"speed": 48.0, "heading": 90.0, "timestamp": T0 + 5_000}
        },
        "field_watermarks": {
            "__connectivity": T0,
            "vehiclespeed": T0,
            "heading": T0 + 5_000
        },
        "pack_voltage": null,
        "pack_current": null,
        "ac_power": null,
        "dc_power": null,
        "connection_id": null,
        "connection_boundary_ms": null,
        "created_at_ms": T0 + 5_000
    })
}

/// The response a Hub stored in the observation the state belongs to.
fn stored_response(state: &Value) -> Map<String, Value> {
    crate::owner_api::allowlisted_provider_response_v1(&json!({"response": state["owner_data"]}))
        .expect("allow-listed response")
}

fn clocks(state: &Value) -> Option<BTreeMap<String, i64>> {
    FleetTelemetryAccumulator::retained_clocks(
        &serde_json::to_vec(state).unwrap(),
        &stored_response(&stored_state()),
        T0 + 5_000,
    )
}

fn expected(entries: &[(&str, i64)]) -> Option<BTreeMap<String, i64>> {
    Some(
        entries
            .iter()
            .map(|(member, time)| ((*member).to_owned(), *time))
            .collect(),
    )
}

#[test]
fn a_stored_state_gives_each_field_the_time_of_its_own_signal() {
    let state = stored_state();
    assert_eq!(
        clocks(&state),
        expected(&[("speed", T0), ("heading", T0 + 5_000)])
    );

    // What was measured before the last connection ended is not shown as current.
    let mut ended = state.clone();
    ended["connection_boundary_ms"] = json!(T0 + 1_000);
    assert_eq!(clocks(&ended), expected(&[("heading", T0 + 5_000)]));

    // Power has the time of the parts it was computed from.
    let mut power = state;
    power["ac_power"] = json!({"value": 0.0, "timestamp_ms": T0 + 100});
    power["dc_power"] = json!({"value": 50.0, "timestamp_ms": T0 + 200});
    power["pack_voltage"] = json!({"value": 400.0, "timestamp_ms": T0 + 300});
    power["pack_current"] = json!({"value": 10.0, "timestamp_ms": T0 + 400});
    assert_eq!(
        clocks(&power),
        expected(&[
            ("speed", T0),
            ("heading", T0 + 5_000),
            ("chargerpower", T0 + 200),
            ("power", T0 + 400),
        ])
    );
}

#[test]
fn a_state_that_did_not_produce_the_snapshot_gives_no_times() {
    let edits: [fn(&mut Value); 7] = [
        |state| state["version"] = json!(1),
        |state| state["created_at_ms"] = json!(T0),
        |state| state["owner_data"]["drive_state"]["speed"] = json!(15.0),
        |state| state["vin"] = json!(OTHER_VIN),
        |state| state["owner_data"]["vin"] = json!(OTHER_VIN),
        |state| state["field_watermarks"]["speed"] = json!(5),
        |state| state["unknown"] = json!(true),
    ];
    for (index, edit) in edits.into_iter().enumerate() {
        let mut state = stored_state();
        edit(&mut state);
        assert_eq!(clocks(&state), None, "edit {index}");
    }
    let response = stored_response(&stored_state());
    assert_eq!(
        FleetTelemetryAccumulator::retained_clocks(b"not json", &response, T0 + 5_000),
        None
    );
}

/// The rows of a car whose last snapshot came from telemetry, as an earlier Hub
/// left them.
fn stored_rows(vehicle_id: Uuid, receiver_state: Option<Vec<u8>>) -> CurrentVehicleRows {
    CurrentVehicleRows {
        observations: vec![ObservationRecord {
            observation_id: 1,
            source_id: Uuid::from_u128(1),
            vehicle_id,
            observed_at_ms: T0 + 5_000,
            received_at_ms: T0 + 5_100,
            payload_sha256: Sha256Digest::of_bytes(b"stored telemetry snapshot"),
            payload: json!({
                "record_type": "fleet_api_vehicle_data_v1",
                "provider_feed": "fleet_telemetry",
                "source_vehicle_id": "70",
                "source_vehicle_state": "online",
                "provider_raw_json": {"response": stored_response(&stored_state())}
            }),
        }],
        receiver_state,
        car: None,
        lifecycle: None,
    }
}

#[test]
fn a_stored_snapshot_never_refreshes_speed_from_a_later_heading() {
    let vehicle_id = Uuid::from_u128(70);
    let summary = |state: Option<&Value>, max_age_ms| {
        let state = state.map(|state| serde_json::to_vec(state).unwrap());
        build_stored_vehicle_summary(
            vehicle_id,
            stored_rows(vehicle_id, state),
            T0 + 5_000,
            max_age_ms,
        )
    };
    let state = stored_state();
    assert!(summary(Some(&state), 5_000).speed_kmh.is_some());
    let expired = summary(Some(&state), 4_999);
    assert_eq!(expired.speed_kmh, None);
    assert_eq!(expired.heading, Some(90.0));
    assert_eq!(expired.observed_at_ms, Some(T0 + 5_000));

    // Neither a group time nor the clock of another response proves motion.
    let mut other = stored_state();
    other["owner_data"]["drive_state"]["speed"] = json!(15.0);
    for state in [None, Some(&other)] {
        let summary = summary(state, 6_000);
        assert_eq!(summary.speed_kmh, None);
        assert_eq!(summary.heading, Some(90.0));
    }
}
