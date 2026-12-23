# SPDX-License-Identifier: Apache-2.0
"""Offline receiver-v1@1.0.1 checks."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import unittest

from jsonschema import Draft202012Validator, ValidationError

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from conformance.receiver_payload import validate_envelope  # noqa: E402

PARENT = ROOT / "profiles/receiver-v1/1.0.0"
PROFILE = ROOT / "profiles/receiver-v1/1.0.1"
LIMIT = 262144
FIELDS = ("version", "received_at_ms", "timestamp_ms")
EARLIEST = 946684800000
INT64_MAX = 2**63 - 1


class RawFloat(str):
    """A JSON number token that carries a fraction or an exponent."""


def parse(body):
    return json.loads(body, parse_float=RawFloat, parse_constant=lambda name: RawFloat(name))


def number_token_ok(envelope):
    """Independent check of the 1.0.1 number-token rule for the three fields."""
    for field in FIELDS:
        value = envelope.get(field)
        if isinstance(value, bool) or not isinstance(value, int):
            return False
    return envelope["version"] == 1 and all(
        EARLIEST <= envelope[f] <= INT64_MAX for f in ("received_at_ms", "timestamp_ms"))


def judge(body):
    """Outcome of the token rule for a raw body, 400 for any unreadable one."""
    try:
        envelope = parse(body)
    except ValueError:
        return 400
    return 204 if isinstance(envelope, dict) and number_token_ok(envelope) else 400


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def stored_size(envelope):
    kind = "".join(c for c in envelope["tx_type"] if c.isascii() and c.isalnum()).lower()
    return len(compact({
        "record_type": "fleet_telemetry_event_v1", "tx_type": kind, "txid": envelope["txid"],
        "envelope_received_at_ms": envelope["received_at_ms"],
        "timestamp_ms": envelope["timestamp_ms"], "payload": envelope["payload"]}))


class ReceiverProfile101Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = json.loads((PROFILE / "profile.json").read_text())
        cls.cases = json.loads((PROFILE / "cases.json").read_text())
        cls.schema = json.loads((PARENT / "receiver-envelope.schema.json").read_text())
        cls.template = json.loads((PARENT / "examples/alert-envelope.json").read_text())

    def test_bundle_matches_sha256sums(self):
        files = sorted(str(p.relative_to(PROFILE)) for p in PROFILE.rglob("*")
                       if p.is_file() and p.name not in ("SHA256SUMS", ".DS_Store"))
        listed = {}
        for line in (PROFILE / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split("  ", 1)
            listed[name] = digest
        self.assertEqual(sorted(listed), files)
        self.assertEqual(list(listed), sorted(listed))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((PROFILE / name).read_bytes()).hexdigest(), digest, name)

    def test_generator_reproduces_the_tree(self):
        result = subprocess.run(
            [sys.executable, "-I", str(ROOT / "tools/build_receiver_profile_101.py"), "--check"],
            capture_output=True, text=True, env={"PYTHONDONTWRITEBYTECODE": "1"})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_parent_is_preserved_and_bound(self):
        sums = (PARENT / "SHA256SUMS").read_bytes()
        self.assertEqual(self.profile["base_profile_sha256"], hashlib.sha256(sums).hexdigest())
        for line in sums.decode().splitlines():
            digest, name = line.split("  ", 1)
            self.assertEqual(hashlib.sha256((PARENT / name).read_bytes()).hexdigest(), digest, name)
        self.assertEqual(len(sums.splitlines()), 6)

    def test_identity_selector_and_route_unchanged(self):
        parent = json.loads((PARENT / "profile.json").read_text())
        self.assertEqual(self.profile["profile_id"], "receiver-v1@1.0.1")
        self.assertEqual(self.profile["wire_profile_id"], parent["profile_id"])
        self.assertEqual(self.profile["behaviour_change"], "none")
        self.assertEqual(self.profile["route"], parent["routes"][0])
        self.assertEqual(self.profile["limits"]["request_body"]["max_bytes"], parent["receiver_body_bytes"])
        self.assertEqual(self.cases["profile_id"], "receiver-v1@1.0.1")

    def test_numeric_fixtures_distinguish_token_one_point_zero_from_integer_one(self):
        integer = (PROFILE / "examples/version-integer-token.json").read_text()
        decimal = (PROFILE / "examples/version-decimal-token.json").read_text()
        self.assertNotEqual(integer, decimal)
        self.assertEqual(integer.replace('"version":1,', '"version":1.0,'), decimal)
        a, b = json.loads(integer), json.loads(decimal)
        self.assertEqual(a, b)  # value semantics cannot tell them apart
        self.assertIsInstance(b["version"], float)
        self.assertIsInstance(a["version"], int)
        validator = Draft202012Validator(self.schema)
        self.assertEqual(list(validator.iter_errors(a)), [])
        self.assertEqual(list(validator.iter_errors(b)), [])  # the 1.0.0 schema admits both
        self.assertEqual(judge(integer), 204)
        self.assertEqual(judge(decimal), 400)  # the 1.0.1 rule does not
        # A generic round trip through a float turns the first body into the second.
        a["version"] = float(a["version"])
        self.assertIn('"version":1.0', json.dumps(a, sort_keys=True, separators=(",", ":")))

    def test_token_cases(self):
        cases = self.cases["version_token_cases"]
        ids = [c["id"] for c in cases]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertEqual([c["id"] for c in cases if c["outcome"] == "accepted"], ["version-integer"])
        decimals = {c["token"] for c in cases if "." in c["token"] or "e" in c["token"].lower()}
        self.assertTrue({"1.0", "1e0", "1E0", "10e-1", "0.1e1"} <= decimals)
        for case in cases:
            with self.subTest(case=case["id"]):
                self.assertIn(case["token"], case["body"])
                self.assertEqual(judge(case["body"]), case["status"])
                self.assertEqual(case["status"], 204 if case["outcome"] == "accepted" else 400)
        # The malformed tokens are not JSON at all.
        for case in cases:
            if case["id"] in ("version-leading-zero", "version-plus-sign"):
                with self.assertRaises(ValueError):
                    json.loads(case["body"])
        self.assertEqual(self.profile["wire_number_tokens"]["fields"], list(FIELDS))

    def test_the_sender_check_gives_the_same_outcome_for_each_token(self):
        for case in self.cases["version_token_cases"]:
            if case["id"] in ("version-leading-zero", "version-plus-sign"):
                continue  # not JSON, so there is no decoded envelope to check
            with self.subTest(case=case["id"]):
                envelope = json.loads(case["body"])
                if case["outcome"] == "accepted":
                    validate_envelope(envelope)
                else:
                    with self.assertRaises(ValidationError):
                        validate_envelope(envelope)

    def test_sized_cases_recompute_from_their_descriptors(self):
        limits = self.profile["limits"]["stored_event_record"]
        self.assertEqual(limits["max_bytes"], LIMIT)
        outcomes = {}
        for case in self.cases["sized_cases"]:
            with self.subTest(case=case["id"]):
                envelope = dict(self.template, tx_type=case["tx_type"],
                                payload={"name": "n", "pad": "x" * case["pad_length"]})
                body = compact(envelope)
                self.assertEqual(len(body), case["body_bytes"])
                self.assertEqual(stored_size(envelope), case["stored_record_bytes"])
                body_over = len(body) > LIMIT
                stored_over = stored_size(envelope) > LIMIT
                expected = 413 if body_over else 400 if stored_over else 204
                self.assertEqual(case["status"], expected)
                outcomes[case["id"]] = case
        a, b = outcomes["stored-record-at-limit"], outcomes["stored-record-one-over"]
        self.assertEqual((a["stored_record_bytes"], b["stored_record_bytes"]), (LIMIT, LIMIT + 1))
        self.assertLess(b["body_bytes"], LIMIT)  # refused although the body fits its cap
        c, d = outcomes["body-at-limit"], outcomes["body-one-over"]
        self.assertEqual((c["body_bytes"], d["body_bytes"]), (LIMIT, LIMIT + 1))
        self.assertLess(c["stored_record_bytes"], LIMIT)

    def test_size_formula_and_example(self):
        limits = self.profile["limits"]["stored_event_record"]
        for txid in ("edge-alert-0003", "a", "x" * 128):
            for kind in ("alerts", "ERRORS", "e-r-r-o-r-s"):
                envelope = dict(self.template, txid=txid, tx_type=kind, payload={"k": "v"})
                normalised = "".join(c for c in kind if c.isalnum()).lower()
                expected = (limits["fixed_bytes"] + len(txid) + len(normalised)
                            + len(str(envelope["received_at_ms"])) + len(str(envelope["timestamp_ms"]))
                            + len(compact(envelope["payload"])))
                self.assertEqual(stored_size(envelope), expected)
        # A quote in txid is escaped and costs one more stored byte.
        plain = dict(self.template, txid="ab", payload={})
        quoted = dict(self.template, txid='a"', payload={})
        self.assertEqual(stored_size(quoted), stored_size(plain) + 1)
        # The documented maximum payload is exactly the largest that fits.
        maximum = limits["example_maximum_compact_payload_bytes"]["bytes"]
        fit = dict(self.template, payload={"p": "x" * (maximum - len('{"p":""}'))})
        self.assertEqual(len(compact(fit["payload"])), maximum)
        self.assertEqual(stored_size(fit), LIMIT)
        over = dict(self.template, payload={"p": "x" * (maximum - len('{"p":""}') + 1)})
        self.assertEqual(stored_size(over), LIMIT + 1)

    def test_stored_example_is_the_alert_record(self):
        stored = json.loads((PROFILE / "examples/stored-event-record.json").read_text())
        self.assertEqual(sorted(stored), sorted(self.profile["limits"]["stored_event_record"]["record_members"]))
        self.assertEqual(stored["envelope_received_at_ms"], self.template["received_at_ms"])
        self.assertEqual(stored["payload"], self.template["payload"])
        self.assertEqual(len(compact(stored)), stored_size(self.template))


if __name__ == "__main__":
    unittest.main()
