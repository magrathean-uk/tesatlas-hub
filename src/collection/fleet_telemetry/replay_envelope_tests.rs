// SPDX-License-Identifier: AGPL-3.0-only

//! The envelopes of the `receiver-v1` 1.0.0 profile, read by the parser.

use super::*;
use crate::fleet_telemetry::decoder::parse;

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/protocol/profiles/receiver-v1/1.0.0");

fn file(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("{PROFILE}/{name}")).unwrap()).unwrap()
}

fn read(envelope: &Value) -> Result<(), ReplayError> {
    parse(&serde_json::to_vec(envelope).unwrap()).map(drop)
}

#[test]
fn every_envelope_vector_of_the_profile_is_read_or_refused_as_stated() {
    let vectors = file("vectors.json");
    let mut positive: Vec<Value> = ["projected", "alert", "error"]
        .iter()
        .map(|kind| file(&format!("examples/{kind}-envelope.json")))
        .collect();
    for name in ["base_envelope", "changed_arrival_envelope", "changed_payload_envelope"] {
        positive.push(vectors["identity"][name].clone());
    }
    for entry in vectors["non_projection_envelopes"].as_array().unwrap() {
        positive.push(entry["envelope"].clone());
    }
    positive.push(vectors["unicode_key_order"]["envelope"].clone());
    assert_eq!(positive.len(), 10);
    for envelope in &positive {
        assert!(read(envelope).is_ok(), "{envelope}");
    }

    let negative = vectors["receiver_negative_envelopes"].as_array().unwrap();
    assert_eq!(negative.len(), 14);
    for entry in negative {
        assert!(read(&entry["envelope"]).is_err(), "{}", entry["id"]);
    }
}

#[test]
fn a_transaction_id_follows_the_schema() {
    let mut envelope = file("examples/projected-envelope.json");
    for (txid, valid) in [
        ("a".repeat(128), true),
        ("a".repeat(129), false),
        (String::new(), false),
        ("a b".to_owned(), false),
        ("é".to_owned(), false),
    ] {
        envelope["txid"] = json!(txid);
        assert_eq!(read(&envelope).is_ok(), valid, "{txid}");
    }
}
