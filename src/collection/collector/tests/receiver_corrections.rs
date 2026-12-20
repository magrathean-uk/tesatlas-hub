// SPDX-License-Identifier: AGPL-3.0-only

use super::{ReceiverRejection, event_record, parse_envelope};
use serde_json::{Value, json};

fn cases() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocol/profiles/receiver-v1/1.0.1/cases.json"
    ))
    .unwrap()
}

#[test]
fn receiver_correction_uses_the_original_number_tokens() {
    let cases = cases();
    let tokens = cases["version_token_cases"].as_array().unwrap();
    assert!(!tokens.is_empty());
    for case in tokens {
        let raw = case["body"].as_str().unwrap().as_bytes();
        assert_eq!(
            parse_envelope(raw).is_ok(),
            case["outcome"] == "accepted",
            "{}",
            case["id"]
        );
    }
}

#[test]
fn receiver_correction_distinguishes_request_and_stored_record_limits() {
    let cases = cases();
    let limits = cases["sized_cases"].as_array().unwrap();
    assert_eq!(limits.len(), 4);
    for case in limits {
        let mut body: Value = serde_json::from_str(include_str!(
            "../../../../protocol/profiles/receiver-v1/1.0.0/examples/alert-envelope.json"
        ))
        .unwrap();
        body["tx_type"] = case["tx_type"].clone();
        body["payload"] = json!({
            "name": "n",
            "pad": "x".repeat(case["pad_length"].as_u64().unwrap() as usize)
        });
        let raw = serde_json::to_vec(&body).unwrap();
        assert_eq!(case["body_bytes"], raw.len(), "{}", case["id"]);
        let parsed = parse_envelope(&raw);
        if case["status"] == 413 {
            assert!(parsed.is_err());
            assert!(raw.len() > cases["limit_bytes"].as_u64().unwrap() as usize);
            continue;
        }
        let envelope = parsed.unwrap();
        let record = event_record(&envelope);
        if case["status"] == 400 {
            assert_eq!(record, Err(ReceiverRejection::Invalid));
        } else {
            assert_eq!(case["status"], 204);
            let stored = serde_json::to_vec(&record.unwrap()).unwrap();
            assert_eq!(case["stored_record_bytes"], stored.len(), "{}", case["id"]);
        }
    }
}
