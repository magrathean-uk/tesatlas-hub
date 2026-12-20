#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Export the receiver-v1@1.0.1 corrective description (Apache-2.0).

receiver-v1@1.0.0 is digest-bound and is only read. 1.0.1 preserves the envelope accepted under
receiver-v1@1.0.0 (the hub-http-v1@1.3.1 pattern). It states two facts the 1.0.0 files leave out:

  * the stored-event-record limit that applies after the Hub adds metadata to an alert or error, and
  * that version, received_at_ms and timestamp_ms are integer number tokens, not merely integral values.

    python tools/build_receiver_profile_101.py          # write profiles/receiver-v1/1.0.1
    python tools/build_receiver_profile_101.py --check  # fail when the tree differs
"""
import argparse
import hashlib
import json
from pathlib import Path

PROTOCOL = Path(__file__).resolve().parents[1]
PARENT = PROTOCOL / "profiles/receiver-v1/1.0.0"
PROFILE = PARENT.with_name("1.0.1")
LIMIT = 262144
RECORD_TYPE = "fleet_telemetry_event_v1"
NUMERIC_FIELDS = ["version", "received_at_ms", "timestamp_ms"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def parent_digest():
    sums = (PARENT / "SHA256SUMS").read_bytes()
    for line in sums.decode("ascii").splitlines():
        expected, name = line.split("  ", 1)
        if digest((PARENT / name).read_bytes()) != expected:
            raise ValueError("changed receiver parent member " + name)
    return digest(sums)


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def stored_record(envelope):
    """The record the Hub stores for an alert or error, serialised compactly."""
    tx_type = "".join(c for c in envelope["tx_type"] if c.isascii() and c.isalnum()).lower()
    return compact({
        "record_type": RECORD_TYPE, "tx_type": tx_type, "txid": envelope["txid"],
        "envelope_received_at_ms": envelope["received_at_ms"],
        "timestamp_ms": envelope["timestamp_ms"], "payload": envelope["payload"]})


def sized(template, tx_type, pad):
    envelope = dict(template, tx_type=tx_type, payload={"name": "n", "pad": "x" * pad})
    return compact(envelope), stored_record(envelope)


def largest_pad(template, tx_type, which, target):
    # Each pad byte adds exactly one byte to the body and to the stored record.
    return target - len(sized(template, tx_type, 0)[which])


def sized_case(template, case_id, text, tx_type, pad, outcome, status):
    body, stored = sized(template, tx_type, pad)
    return {"id": case_id, "description": text, "tx_type": tx_type, "pad_length": pad,
            "body_bytes": len(body), "stored_record_bytes": len(stored),
            "outcome": outcome, "status": status}


def overhead(template):
    """Stored bytes besides txid, tx_type, both timestamps and the compact payload."""
    envelope = dict(template, txid="", tx_type="", received_at_ms=0, timestamp_ms=0, payload={})
    return len(stored_record(envelope)) - 2 - 1 - 1  # payload braces, then the two one-digit zeros


def raw_body(version_token="1", received="1800000000300", timestamp="1800000000200"):
    return ('{"payload":{"createdAt":"2027-01-15T08:00:00.200Z","name":"userPresent"},'
            f'"received_at_ms":{received},"timestamp_ms":{timestamp},"tx_type":"alerts",'
            f'"txid":"edge-alert-0003","version":{version_token},"vin":"5YJ3E1EA7KF000001"}}')


def token_cases():
    cases = []

    def add(case_id, text, token, field="version", accepted=False):
        kwargs = {"version": {"version_token": token}, "received_at_ms": {"received": token},
                  "timestamp_ms": {"timestamp": token}}[field]
        cases.append({"id": case_id, "description": text, "field": field, "token": token,
                      "body": raw_body(**kwargs), "outcome": "accepted" if accepted else "rejected",
                      "status": 204 if accepted else 400})

    add("version-integer", "The one accepted version token.", "1", accepted=True)
    for token, name in [("1.0", "decimal-point"), ("1.00", "two-decimals"), ("1e0", "exponent"),
                        ("1E0", "upper-exponent"), ("1.0e0", "decimal-exponent"), ("10e-1", "negative-exponent"),
                        ("0.1e1", "shifted"), ("1e+0", "signed-exponent")]:
        add("version-" + name, f"Integral value written as {token}: valid JSON Schema integer, rejected by the Hub.", token)
    for token, name in [('"1"', "string"), ("true", "boolean"), ("null", "null"), ("[1]", "array"),
                        ("2", "other"), ("0", "zero"), ("-1", "negative"), ("4294967297", "overflow")]:
        add("version-" + name, f"version token {token}.", token)
    for token, name in [("01", "leading-zero"), ("+1", "plus-sign")]:
        add("version-" + name, f"{token} makes the request malformed.", token)
    add("received-at-decimal-point", "An integral received_at_ms written with a fraction is rejected.",
        "1800000000300.0", "received_at_ms")
    add("timestamp-exponent", "An integral timestamp_ms written with an exponent is rejected.",
        "1.8000000002e12", "timestamp_ms")
    return cases


def documents():
    template = json.loads((PARENT / "examples/alert-envelope.json").read_bytes())
    fixed = overhead(template)
    # Binding cases: an alert whose stored form binds, then one whose request body binds.
    stored_pad = largest_pad(template, "alerts", 1, LIMIT)
    long_type = "alerts" + "-" * 58
    body_pad = largest_pad(template, long_type, 0, LIMIT)
    sized_cases = [
        sized_case(template, "stored-record-at-limit", "Stored record is exactly 262144 bytes. The body is smaller.",
                   "alerts", stored_pad, "accepted", 204),
        sized_case(template, "stored-record-one-over", "One more payload byte makes the stored record 262145 bytes and the request is refused although the body is under its cap.",
                   "alerts", stored_pad + 1, "rejected", 400),
        sized_case(template, "body-at-limit", "A 64-byte raw tx_type normalises to alerts, so the body reaches exactly 262144 bytes with a smaller stored record.",
                   long_type, body_pad, "accepted", 204),
        sized_case(template, "body-one-over", "One more payload byte makes the body 262145 bytes. The route refuses it before the handler (informative status).",
                   long_type, body_pad + 1, "rejected", 413),
    ]
    maximum_payload = LIMIT - fixed - len(template["txid"]) - len("alerts") - len(str(template["received_at_ms"])) - len(str(template["timestamp_ms"]))
    profile = {
        "profile_id": "receiver-v1@1.0.1",
        "wire_profile_id": "receiver-v1@1.0.0",
        "base_profile_sha256": parent_digest(),
        "route": {"method": "POST", "path": "/v1/internal/fleet-telemetry", "success_status": 204},
        "behaviour_change": "none",
        "corrects": ["receiver-v1@1.0.0 profile.json limits", "receiver-v1@1.0.0 receiver-envelope.schema.json properties.version"],
        "limits": {
            "request_body": {
                "max_bytes": LIMIT, "inclusive": True, "unit": "bytes of the whole POST body",
                "over_limit": "The route refuses an oversized body before invoking the handler (HTTP 413, informative). The parser also checks length.",
                "applies_to": "every envelope kind"},
            "stored_event_record": {
                "max_bytes": LIMIT, "inclusive": True, "unit": "bytes of the compact UTF-8 JSON record the Hub stores",
                "applies_to": "tx_type values that normalise to alerts or errors",
                "record_members": {
                    "record_type": RECORD_TYPE, "tx_type": "the normalised value (alerts or errors)",
                    "txid": "as sent", "envelope_received_at_ms": "received_at_ms of the envelope",
                    "timestamp_ms": "timestamp_ms of the envelope", "payload": "the payload object"},
                "serialisation": "Compact JSON with no insignificant whitespace, UTF-8, strings escaped by the minimal JSON rules. The payload is re-serialised from its parsed value, so whitespace, escape sequences and number spelling may make its stored length differ from its request length in either direction.",
                "size_formula": "stored_bytes = fixed_bytes + len(escaped txid) + len(normalised tx_type) + digits(received_at_ms) + digits(timestamp_ms) + len(compact payload)",
                "fixed_bytes": fixed,
                "fixed_bytes_note": "Bytes of the record besides the quoted txid and tx_type contents, the digits of both timestamps and the compact payload, counting the payload's own braces in its length.",
                "example_maximum_compact_payload_bytes": {
                    "for": "the alert example: txid edge-alert-0003, tx_type alerts, 13-digit timestamps",
                    "bytes": maximum_payload},
                "over_limit": "HTTP 400, decided before any clock read, store access or identity lookup.",
                "independence": "The two limits are independent. Adding metadata and dropping version, vin and the raw tx_type spelling can put either representation over its own cap while the other still fits."}
        },
        "wire_number_tokens": {
            "fields": NUMERIC_FIELDS,
            "grammar": "-?(0|[1-9][0-9]*)",
            "rule": "The raw JSON number token of each field has no fraction and no exponent. A token such as 1.0, 1e0 or 10e-1 is rejected with HTTP 400 even though its value is integral.",
            "version_accepted_token": "1",
            "range": "version must be 1 and both timestamps must be within the 1.0.0 schema range.",
            "json_schema_note": "JSON Schema integer and const 1 compare values, so receiver-envelope.schema.json of 1.0.0 admits the token 1.0. Apply this token rule as well as the schema.",
            "sender_guidance": "Write these fields from integer types and check the serialised text. A serialiser that renders version as 1.0 produces a rejected body.",
            "payload_numbers": "Numbers inside payload may carry fractions and exponents."
        },
        "cases": "cases.json",
        "examples": {"version-integer-token": "examples/version-integer-token.json",
                     "version-decimal-token": "examples/version-decimal-token.json",
                     "stored-event-record": "examples/stored-event-record.json"},
        "kind": "correction supplement",
        "source_basis": "The route body limit, envelope parser, event record and observation store limit."
    }
    cases = {"profile_id": "receiver-v1@1.0.1", "limit_bytes": LIMIT, "version_token_cases": token_cases(),
             "sized_cases": sized_cases, "sized_case_envelope": "examples/alert-envelope.json of receiver-v1@1.0.0 with tx_type and payload replaced. The payload is {\"name\":\"n\",\"pad\":\"x\" repeated pad_length}. The body is compact JSON with keys in ascending order"}
    return profile, cases, template


def build():
    profile, cases, template = documents()
    stored = json.loads(stored_record(template))
    texts = {
        "profile.json": (json.dumps(profile, indent=2, sort_keys=True) + "\n").encode(),
        "cases.json": (json.dumps(cases, indent=2, sort_keys=True) + "\n").encode(),
        "examples/stored-event-record.json": (json.dumps(stored, indent=2, sort_keys=True) + "\n").encode(),
        "examples/version-integer-token.json": (raw_body("1") + "\n").encode(),
        "examples/version-decimal-token.json": (raw_body("1.0") + "\n").encode(),
    }
    texts["SHA256SUMS"] = "".join(f"{digest(texts[n])}  {n}\n" for n in sorted(texts)).encode()
    return texts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    files = build()
    if args.check:
        actual = {p.relative_to(PROFILE).as_posix(): p.read_bytes() for p in PROFILE.rglob("*") if p.is_file()}
        if actual != files:
            raise SystemExit("receiver-v1@1.0.1 differs")
    else:
        for name, data in files.items():
            path = PROFILE / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    print("receiver-v1@1.0.1 sha256=" + digest(files["SHA256SUMS"]))


if __name__ == "__main__":
    main()
