# SPDX-License-Identifier: Apache-2.0
"""Exact wire checks for the standalone schema 2.2 GET."""
import base64
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from jsonschema import Draft202012Validator

from conformance import hub_sync_noop as noop

ROOT = Path(__file__).resolve().parents[1]
PATH = "/v1/vehicles/{vehicle_id}/sync/noop"


def encode(value):
    return json.dumps(value, separators=(",", ":")).encode()


class NoopTests(unittest.TestCase):
    def setUp(self):
        self.body = (noop.PROFILE / "examples/state.json").read_bytes()
        self.state = json.loads(self.body)
        case = json.loads((noop.PROFILE / "cases.json").read_bytes())
        self.headers = case["headers"]["state"]
        self.args = dict(public_key_hex=case["public_key_hex"], vehicle_id=case["vehicle_id"],
                         manifest_headers=case["headers"]["manifest"],
                         manifest_raw=(noop.PROFILE / "examples/manifest.json").read_bytes())
        self.key = Ed25519PrivateKey.generate()

    def sign(self, raw):
        headers = self.headers.copy()
        headers[noop.SIGNATURE] = base64.b64encode(self.key.sign(raw)).decode()
        return headers

    def pair(self, state, manifest=None):
        raw = state if isinstance(state, bytes) else encode(state)
        args = self.args.copy()
        args["public_key_hex"] = self.key.public_key().public_bytes_raw().hex()
        if manifest is not None:
            args["manifest_raw"] = encode(manifest)
        args["manifest_headers"] = self.sign(args["manifest_raw"])
        return noop.validate_response(200, self.sign(raw), raw, **args)

    def test_versioned_openapi_preserves_post(self):
        new = json.loads((noop.PROFILE / "openapi.json").read_bytes())
        old = json.loads((noop.hub_sync.PROFILE / "openapi.json").read_bytes())
        self.assertEqual(new["info"]["version"], "1.3.1")
        get = new["paths"].pop(PATH)["get"]
        old["paths"].pop(PATH)
        self.assertEqual(old["paths"], json.loads(json.dumps(new["paths"]).replace("../1.3.0/", "")))
        self.assertEqual(get["parameters"][-1]["name"], "x-teslatlas-supported-schemas")
        ok = get["responses"]["200"]
        self.assertTrue(ok["headers"][noop.SIGNATURE]["required"])
        schema = ok["content"]["application/json"]["schema"]["$ref"]
        contract = json.loads((noop.PROFILE / schema).read_bytes())
        Draft202012Validator.check_schema(contract)
        Draft202012Validator(contract).validate(self.state)
        post = noop.hub_sync.PROFILE / "examples/sync-noop-signed.json"
        with self.assertRaises(noop.ContractError):
            self.pair(json.loads(post.read_bytes())["receipt"])

    def test_profile_checker_detects_tamper_and_extra_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "SHA256SUMS").write_bytes((noop.PROFILE / "SHA256SUMS").read_bytes())
            (root / "extra").write_bytes(b"x")
            with self.assertRaises(noop.ContractError):
                noop.load_profile(root)
            (root / "SHA256SUMS").write_bytes(b"")
            with self.assertRaises(noop.ContractError):
                noop.load_profile(root)

    def test_runner_checks_new_contract_by_name(self):
        result = subprocess.run([sys.executable, str(ROOT / "conformance/runner.py"), "--json",
                                 "--profile", noop.PROFILE_ID], capture_output=True, timeout=120)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout), {
            "profiles": [noop.PROFILE_ID], "runs": 6, "passed": 6, "failed": 0, "failures": [],
        })

    def test_detached_signature_on_both_exact_bodies(self):
        self.assertEqual(noop.validate_response(200, self.headers, self.body, **self.args), self.state)
        for headers, body, args in (
            (self.headers, self.body + b" ", self.args),
            (self.headers, self.body, dict(self.args, manifest_raw=self.args["manifest_raw"] + b" ")),
            (self.headers, self.body, dict(self.args, public_key_hex=self.key.public_key().public_bytes_raw().hex())),
            (self.headers, self.body, dict(self.args, manifest_headers=self.headers)),
            (self.headers, b" " * (2 * 1024 * 1024 + 1), self.args),
        ):
            with self.assertRaises(noop.ContractError):
                noop.validate_response(200, headers, body, **args)
        for name in ("content-type", "cache-control", noop.SIGNATURE):
            missing = {k: v for k, v in self.headers.items() if k != name}
            doubled = list(self.headers.items()) + [(name.upper(), self.headers[name])]
            for fields in (missing, doubled):
                with self.assertRaises(noop.ContractError):
                    noop.validate_response(200, fields, self.body, **self.args)

    def test_correctly_signed_invalid_state(self):
        for state in (self.body.replace(b'"generation":1', b'"generation":1,"generation":1'),
                      dict(self.state, signature=self.headers[noop.SIGNATURE]),
                      dict(self.state, sourceWitness=None), dict(self.state, generation=True),
                      dict(self.state, generation=1.0), dict(self.state, head_sequence=-1),
                      dict(self.state, projection_schema="2.1")):
            with self.assertRaises(noop.ContractError):
                self.pair(state)

    def test_signed_head_binding(self):
        for field in ("installation_id", "account_id", "vehicle_id", "snapshot_id", "generation",
                      "head_sequence", "pack_sha256", "terminal_cursor"):
            wrong = self.state.copy()
            if field.endswith("_id"):
                wrong[field] = "00000000-0000-4000-8000-000000000099"
            elif isinstance(wrong[field], int):
                wrong[field] += 1
            else:
                wrong[field] = "d" * 64
            with self.subTest(field=field), self.assertRaises(noop.ContractError):
                self.pair(wrong)
        manifest = json.loads(self.args["manifest_raw"])
        for wrong in (dict(manifest, chunk_count=True), dict(manifest, chunks=[]),
                      dict(manifest, chunks=manifest["chunks"] * 2),
                      dict(manifest, schema={"major": 2, "minor": 1})):
            with self.assertRaises(noop.ContractError):
                self.pair(self.state, wrong)

    def test_unavailable_response(self):
        headers = {"Cache-Control": "no-store"}
        self.assertIsNone(noop.validate_response(406, headers, b"", **self.args))
        for fields, raw in (({}, b""), (headers, b"{}"), (self.headers, b"")):
            with self.assertRaises(noop.ContractError):
                noop.validate_response(406, fields, raw, **self.args)

    def test_optional_witness_is_bound_to_the_same_pack_and_counts(self):
        witness = {
            "selectedCarId": 101, "schema": "teslatlas-pg-source-witness-v1",
            "sourceTransaction": "read_only_repeatable_read_exported_snapshot",
            "observedMigrationCount": 1, "observedMigrationVersion": 1, "sourceRevision": "a" * 40,
            "packSha256": self.state["pack_sha256"], "headSequence": self.state["head_sequence"],
            "terminalCursorSha256": noop.digest(self.state["terminal_cursor"].encode()),
            **dict.fromkeys(("sourceCaptureSha256", "carIdentitySha256", "sourceSchemaFingerprint",
                             "postgresSnapshotSha256", "pinnedMigrationSetSha256"), "b" * 64),
        }
        for side in ("source", "hub"):
            for name, val in dict(LogicalSha256="d" * 64, RowCount=2, CompletedRowCount=1,
                                  OpenRowCount=1, NullVersionRowCount=0, EmptyVersionRowCount=0,
                                  StartMinPgUs=100, StartMaxPgUs=501, EndMinPgUs=400, EndMaxPgUs=400).items():
                witness[side + name] = val
        state = dict(self.state, sourceWitness=witness)
        self.assertEqual(self.pair(state), state)
        for patch in (dict(hubRowCount=3), dict(sourceRowCount=3, hubRowCount=3),
                      dict(sourceStartMinPgUs=502, hubStartMinPgUs=502), dict(headSequence=43),
                      dict(terminalCursorSha256="f" * 64), dict(packSha256="e" * 64)):
            wrong = copy.deepcopy(state)
            wrong["sourceWitness"].update(patch)
            with self.assertRaises(noop.ContractError):
                self.pair(wrong)
