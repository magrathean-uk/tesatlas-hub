# SPDX-License-Identifier: Apache-2.0
"""Validate correction supplements against frozen profiles and real pack bytes."""
import copy
import hashlib
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest

from jsonschema import Draft202012Validator
from openapi_spec_validator import validate as validate_openapi
import zstandard

from conformance import hub_sync, hub_sync_14

ROOT = Path(__file__).resolve().parents[1] / "profiles/hub-sync-v1"
CHECKPOINT = ROOT / "1.3.2"
METADATA = ROOT / "1.4.1"
CASES = ROOT / "1.4.2"
FOLD = ROOT / "1.5.1"
VEHICLE = "11111111-1111-4111-8111-111111111111"


def read(path):
    return json.loads(path.read_bytes())


def example(name):
    return read(CHECKPOINT / "examples" / f"{name}.json")


class CorrectionTests(unittest.TestCase):
    def test_corrections_pin_the_original_wire_versions(self):
        for version, base in ((CHECKPOINT, "1.3.0"), (METADATA, "1.4.0"), (CASES, "1.4.0"), (FOLD, "1.5.0")):
            with self.subTest(version=version.name):
                profile = read(version / "profile.json")
                self.assertEqual(profile["profile_id"], f"hub-sync-v1@{version.name}")
                self.assertEqual(profile["wire_profile_id"], f"hub-sync-v1@{base}")
                self.assertEqual(profile["base_profile_sha256"],
                                 hashlib.sha256((ROOT / base / "SHA256SUMS").read_bytes()).hexdigest())
                expected = {str(p.relative_to(version)): hashlib.sha256(p.read_bytes()).hexdigest()
                            for p in version.rglob("*") if p.is_file() and p.name != "SHA256SUMS"}
                listing = (version / "SHA256SUMS").read_text().splitlines()
                self.assertEqual(listing, [f"{expected[p]}  {p}" for p in sorted(expected)])
        self.assertEqual(read(CHECKPOINT / "profile.json")["inherits"]["sha256"],
                         hashlib.sha256((ROOT / "1.3.1/SHA256SUMS").read_bytes()).hexdigest())

    def test_signed_controls_and_retry_share_real_checkpoints(self):
        bootstrap = example("schema-2-1-single-pack-manifest")["manifest"]
        replacement = example("schema-2-2-multi-chunk-manifest")["manifest"]
        small = example("schema-2-2-single-small-chunk-manifest")["manifest"]
        changed = example("changes-since-changed-set")["receipt"]
        unchanged = example("changes-since-no-change")["receipt"]
        rebase = example("changes-since-rebase-after-compaction")["response"]
        for manifest in (bootstrap, replacement, small):
            self.assertEqual(hub_sync.validate_manifest(manifest, VEHICLE), [])
        for status, body in ((200, changed), (200, unchanged), (409, rebase)):
            self.assertEqual(hub_sync.validate_response(status, body, VEHICLE), [])
        for manifest, request in ((bootstrap, example("changes-since-request")["request"]),
                                  (replacement, rebase["retry_request"])):
            self.assertEqual(hub_sync.validate_request(request), [])
            self.assertEqual(manifest["sequence"], request["from_sequence"])
            self.assertEqual(manifest["receipt_id"], request["base_receipt_id"])
            self.assertEqual(manifest["schema_version"], request["base_manifest_schema"])
        for receipt, field in ((changed, "from_sequence"), (unchanged, "sequence")):
            self.assertEqual(receipt["base_receipt_id"], bootstrap["receipt_id"])
            self.assertEqual(receipt["base_manifest_schema"], bootstrap["schema_version"])
            self.assertEqual(receipt[field], bootstrap["sequence"])
        self.assertEqual(rebase["requested_base_receipt_id"], bootstrap["receipt_id"])
        self.assertEqual(rebase["requested_from_sequence"], bootstrap["sequence"])
        self.assertEqual(rebase["requested_base_manifest_schema"], bootstrap["schema_version"])
        for field in ("chunks", "sequence", "receipt_id", "manifest_id"):
            self.assertEqual(rebase["replacement"][field], replacement[field])
        self.assertEqual(rebase["replacement"]["manifest_schema"], replacement["schema_version"])
        for body in (bootstrap, replacement, small, changed, rebase["replacement"]):
            packs = [body["pack"]] if "pack" in body else [c["pack"] for c in body["chunks"]]
            self.assertTrue(packs)
            for pack in packs:
                self.assertEqual(pack["object_name"], pack["sha256"] + ".sqlite.zst")

    def test_openapi_range_contract_matches_http_examples(self):
        path = CHECKPOINT / "openapi.json"
        api = read(path)
        validate_openapi(api, base_uri=path.as_uri())
        operation = api["paths"]["/v1/packs/sha256/{object_name}"]["get"]
        params = {p["name"]: p["schema"] for p in operation["parameters"]}
        self.assertTrue({"object_name", "Range", "If-Range"} <= params.keys())
        table = read(CHECKPOINT / "cases.json")
        pack = table["pack"]
        name = Draft202012Validator(params["object_name"])
        self.assertTrue(name.is_valid(pack["object_name"]))
        self.assertFalse(name.is_valid("part-0.sqlite.zst"))
        self.assertEqual({c["status"] for c in table["cases"]}, {200, 206, 416})
        for case in table["cases"]:
            with self.subTest(case=case["id"]):
                for key, value in case["request"].items():
                    Draft202012Validator(params[key]).validate(value)
                headers = operation["responses"][str(case["status"])]["headers"]
                actual = case["headers"]
                self.assertEqual({k for k, v in headers.items() if v["required"]}, set(actual))
                for key, value in actual.items():
                    Draft202012Validator(headers[key]["schema"]).validate(value)
                length = pack["compressed_bytes"]
                self.assertEqual(actual["Accept-Ranges"], "bytes")
                if case["status"] == 416:
                    self.assertEqual(actual["Content-Range"], f"bytes */{length}")
                    continue
                self.assertEqual(actual["ETag"], '"' + pack["sha256"] + '"')
                if case["status"] == 206:
                    self.assertEqual(actual["Content-Range"], f"bytes 0-1023/{length}")
                    self.assertEqual(actual["Content-Length"], 1024)
                    self.assertEqual(actual["ETag"], case["request"]["If-Range"])
                else:
                    self.assertNotIn("Content-Range", actual)
                    self.assertEqual(actual["Content-Length"], length)

    def test_metadata_matches_the_receipt_the_sqlite_pack_and_the_reader(self):
        table = read(METADATA / "cases.json")
        receipt = read(METADATA / table["receipt"])["receipt"]
        compressed = (METADATA / table["pack"]).read_bytes()
        hub_sync_14.verify_pack(receipt, compressed)
        rules = read(METADATA / "physical-delta-pack-v1-contract.json")["delta_metadata"]
        self.assertEqual((rules["key_set"], rules["storage_class"]), ("exactly_once_no_other_keys", "TEXT"))
        expected = {}
        for name, binding in rules["bindings"].items():
            value = receipt
            for key in binding["receipt_json_pointer"][1:].split("/"):
                value = value[key]
            self.assertIs(type(value), {"integer": int, "string": str}[binding["form"]])
            expected[name] = str(value)
        self.assertEqual(len(expected), 15)
        self.assertEqual(expected, read(METADATA / table["metadata"]))
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "test.sqlite"
            hub_sync_14._decompress_pack(compressed, path, receipt["total_uncompressed_bytes"])
            original = path.read_bytes()
            for case in table["cases"]:
                with self.subTest(case=case["id"]):
                    path.write_bytes(original)
                    db = sqlite3.connect(path)
                    try:
                        self.assertEqual(expected, dict(db.execute("SELECT key, value FROM delta_metadata")))
                        mutated = expected.copy()
                        if "remove" in case:
                            del mutated[case["remove"]]
                        mutated.update(case.get("set", {}))
                        self.assertEqual(case["accepted"], expected == mutated)
                        if case["id"] == "wrong-storage-class":
                            # SQLite converts bound integers to TEXT in a strict TEXT column.
                            # A BLOB is the distinct, non-coercible storage class here.
                            with self.assertRaises(sqlite3.IntegrityError):
                                db.execute("UPDATE delta_metadata SET value=x'31' WHERE key='generation'")
                            continue
                        if case["accepted"]:
                            continue
                        db.execute("DELETE FROM delta_metadata")
                        db.executemany("INSERT INTO delta_metadata VALUES (?, ?)", mutated.items())
                        db.commit()
                    finally:
                        db.close()
                    data = zstandard.ZstdCompressor().compress(path.read_bytes())
                    test_receipt = copy.deepcopy(receipt)
                    test_receipt["total_uncompressed_bytes"] = path.stat().st_size
                    test_receipt["chunks"][0]["pack"].update(
                        compressed_bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
                    with self.assertRaisesRegex(hub_sync_14.ContractError, "physical pack binding mismatch"):
                        hub_sync_14.verify_pack(test_receipt, data)

    def test_each_physical_changed_set_case_gives_its_recorded_outcome(self):
        results = list(hub_sync_14.run_fixture_cases())
        self.assertEqual([item for item in results if not item["passed"]], [])
        original = read(ROOT / "1.4.0/cases.json")["cases"]
        corrected = read(CASES / "cases.json")["cases"]
        self.assertEqual([item["case_id"] for item in results], [case["id"] for case in original])
        self.assertEqual(read(CASES / "profile.json")["replaces_files"], ["cases.json"])
        # The published list keeps its outcomes, but for the one no validator can give.
        changed = {}
        for before, after in zip(original, corrected, strict=True):
            self.assertEqual(before["status"], after["status"])
            if before["expected_errors"] != after["expected_errors"]:
                changed[after["id"]] = after["expected_errors"]
        self.assertEqual(changed, {"physical-changed-set-unsupported-client": ["request violates 1.4 schema"]})

    def test_publication_and_retention_have_separate_fold_conditions(self):
        supplement = read(FOLD / "profile.json")
        self.assertEqual(supplement["replaces"], ["/live_rules/live_fold_only_for"])
        rules = supplement["live_rules"]
        self.assertIs(rules["retention"]["requires_oversized_root"], False)
        actions = {}
        for case in read(FOLD / "cases.json")["cases"]:
            group = rules[case["context"]]
            condition = (case["closure"] if case["context"] == "publication" else
                         "before_pruning_current_head" if case["prune"] else "without_fold")
            self.assertEqual(case["expected"], group[condition])
            if "reason" in case:
                self.assertEqual(group["fold_rebase_reason"], case["reason"])
            actions[case["id"]] = (case["expected"], case.get("reason"))
        self.assertEqual(actions, {
            "fits": ("publish_one_step", None),
            "split": ("split_into_consecutive_root_closed_steps", None),
            "oversized-root": ("fold_before_serving_new_head", "head_changed"),
            "retain": ("retain_all_steps_of_current_head_from_1", None),
            "prune": ("fold_into_new_head", "live_retention"),
        })


if __name__ == "__main__":
    unittest.main()
