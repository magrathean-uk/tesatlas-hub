# SPDX-License-Identifier: Apache-2.0
"""Offline receiver-v1@1.0.1 checks."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from jsonschema import ValidationError

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from conformance.receiver_payload import validate_envelope  # noqa: E402

PARENT = ROOT / "profiles/receiver-v1/1.0.0"
PROFILE = ROOT / "profiles/receiver-v1/1.0.1"
LIMIT = 262144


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

    def test_generator_reproduces_the_tree(self):
        result = subprocess.run(
            [sys.executable, "-I", str(ROOT / "tools/build_receiver_profile_101.py"), "--check"],
            capture_output=True, text=True, env={"PYTHONDONTWRITEBYTECODE": "1"})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_identity_selector_and_route_unchanged(self):
        parent = json.loads((PARENT / "profile.json").read_text())
        self.assertEqual(self.profile["profile_id"], "receiver-v1@1.0.1")
        self.assertEqual(self.profile["wire_profile_id"], parent["profile_id"])
        self.assertEqual(self.profile["behaviour_change"], "none")
        self.assertEqual(self.profile["route"], parent["routes"][0])
        self.assertEqual(self.profile["limits"]["request_body"]["max_bytes"], parent["receiver_body_bytes"])
        self.assertEqual(self.cases["profile_id"], "receiver-v1@1.0.1")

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
