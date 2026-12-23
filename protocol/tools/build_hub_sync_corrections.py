#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build additive errata for three published Hub sync contracts."""
import argparse
import hashlib
import json
from pathlib import Path

import build_hub_sync_profile as base

ROOT = Path(__file__).resolve().parents[1] / "profiles" / "hub-sync-v1"
PINS = {
    "1.3.0": "f7e990ccf62f3b7462838d583777694819bfa63b5f71cf8a30e3ce4e39bf6013",
    "1.3.1": "ca6dd36078a867f1fb67a8198e9afdf93969bb5f0e327ba3fbb86939a38ea6be",
    "1.4.0": "5e7020d8ff38e8b1a5a6c50f079cddfdfae605d87f9f27f471edb0bf76901c02",
    "1.5.0": "38b34650d19e560565f4ac1ee4999d89a21d5ed62daff0f0ef91a9c414a4f3c2",
}
PACK_PATH = "/v1/packs/sha256/{object_name}"
OBJECT_NAME = r"^[0-9a-f]{64}\.sqlite\.zst$"
STRONG_ETAG = '^"[0-9a-f]{64}"$'


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def encode(obj):
    return (json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()


def parent(version):
    path = ROOT / version
    sums = (path / "SHA256SUMS").read_bytes()
    if sha(sums) != PINS[version]:
        raise ValueError(f"unexpected digest for {version}")
    for line in sums.decode().splitlines():
        digest, name = line.split("  ", 1)
        if sha((path / name).read_bytes()) != digest:
            raise ValueError(f"modified base file {version}/{name}")
    return path


def descriptor(version, wire_version):
    return {
        "profile_id": f"hub-sync-v1@{version}",
        "wire_profile_id": f"hub-sync-v1@{wire_version}",
        "base_profile_sha256": PINS[wire_version],
        "scope": "Apply the listed corrections to the base contract. Keep its request selector and capability negotiation.",
    }


def pack_api():
    """Carry forward the separate 1.3.1 GET correction and all original refs."""
    def rebase(ref):
        if ref.get("$ref") == "noop-state.schema.json":
            ref["$ref"] = "../1.3.1/noop-state.schema.json"
        return ref

    api = json.loads((parent("1.3.1") / "openapi.json").read_bytes(), object_hook=rebase)
    api["info"]["version"] = "1.3.2"
    get = api["paths"][PACK_PATH]["get"]
    get["parameters"][0]["schema"] = {"type": "string", "pattern": OBJECT_NAME}
    get["parameters"].extend([
        {
            "name": "Range", "in": "header", "required": False,
            "description": "One inclusive byte range. Multiple ranges and unsatisfiable ranges receive 416.",
            "schema": {"type": "string", "pattern": r"^bytes=(?:[0-9]+-[0-9]*|-[0-9]+)$"},
            "example": "bytes=0-1023",
        },
        {
            "name": "If-Range", "in": "header", "required": False,
            "description": "Only an exact strong ETag match honours Range. Otherwise the full representation is returned.",
            "schema": {"type": "string"},
        },
    ])
    headers = {
        "Accept-Ranges": {"required": True, "schema": {"type": "string", "const": "bytes"}},
        "ETag": {"required": True, "description": "The quoted lowercase SHA-256 of the complete object.",
                 "schema": {"type": "string", "pattern": STRONG_ETAG}},
        "Content-Length": {"required": True, "schema": {"type": "integer", "minimum": 1}},
    }
    responses = get["responses"]
    responses["200"]["headers"] = headers
    responses["206"]["headers"] = {
        **headers,
        "Content-Range": {"required": True, "schema": {"type": "string", "pattern": r"^bytes [0-9]+-[0-9]+/[0-9]+$"}},
    }
    responses["416"] = {
        "description": "Unsatisfiable or malformed byte range. The response body is empty.",
        "headers": {
            "Accept-Ranges": headers["Accept-Ranges"],
            "Content-Range": {"required": True, "schema": {"type": "string", "pattern": r"^bytes \*/[0-9]+$"}},
        },
    }
    return api


def checkpoint_files():
    folder = parent("1.3.0") / "examples"
    names = [
        "changes-since-request", "changes-since-changed-set", "changes-since-no-change",
        "changes-since-rebase-after-compaction", "schema-2-1-single-pack-manifest",
        "schema-2-2-multi-chunk-manifest", "schema-2-2-single-small-chunk-manifest",
    ]
    examples = {name: json.loads((folder / (name + ".json")).read_bytes()) for name in names}
    request = examples["changes-since-request"]["request"]
    first = examples["schema-2-1-single-pack-manifest"]["manifest"]
    first.update(manifest_id="manifest_demo_000042", sequence=request["from_sequence"])
    replacement = examples["changes-since-rebase-after-compaction"]["response"]["replacement"]
    full = examples["schema-2-2-multi-chunk-manifest"]["manifest"]
    full.update(receipt_id=replacement["receipt_id"], chunks=replacement["chunks"])
    for example in examples.values():
        for key in ("manifest", "receipt", "response"):
            if key not in example:
                continue
            body = example[key]
            desc = body.get("replacement", body)
            packs = [chunk["pack"] for chunk in desc.get("chunks", [])]
            if "pack" in desc:
                packs.append(desc["pack"])
            for pack in packs:
                pack["object_name"] = pack["sha256"] + ".sqlite.zst"
            base.sign_fixture(body)

    profile = {
        **descriptor("1.3.2", "1.3.0"),
        "inherits": {"profile_id": "hub-sync-v1@1.3.1", "sha256": PINS["1.3.1"]},
        "openapi": "openapi.json",
        "examples": {name: f"examples/{name}.json" for name in names},
        "examples_scope": "These signed control examples replace the same named examples in 1.3.0. Pack digests and sizes are synthetic. No payload files are supplied.",
        "pack_object_name": {"pattern": OBJECT_NAME, "source": "pack.sha256", "suffix": ".sqlite.zst"},
        "checkpoint": "The request names the bootstrap receipt, schema and sequence. The retry names the signed replacement, including its new schema.",
    }
    headers = {"Accept-Ranges": "bytes", "ETag": '"' + first["pack"]["sha256"] + '"'}
    length = first["pack"]["compressed_bytes"]
    cases = [
        {"id": "full", "request": {}, "status": 200, "headers": {**headers, "Content-Length": length}},
        {"id": "range", "request": {"Range": "bytes=0-1023", "If-Range": headers["ETag"]},
         "status": 206, "headers": {**headers, "Content-Length": 1024, "Content-Range": f"bytes 0-1023/{length}"}},
        {"id": "different-etag", "request": {"Range": "bytes=0-1023", "If-Range": '"older"'},
         "status": 200, "headers": {**headers, "Content-Length": length}},
        {"id": "beyond-end", "request": {"Range": f"bytes={length}-"}, "status": 416,
         "headers": {"Accept-Ranges": "bytes", "Content-Range": f"bytes */{length}"}},
    ]
    return {
        "profile.json": profile, "openapi.json": pack_api(),
        "cases.json": {"profile_id": profile["profile_id"], "pack": first["pack"], "cases": cases},
        **{f"examples/{name}.json": value for name, value in examples.items()},
    }


def metadata_files():
    folder = parent("1.4.0")
    profile = descriptor("1.4.1", "1.4.0")
    profile["pack_contract"] = "physical-delta-pack-v1-contract.json"
    contract = json.loads((folder / profile["pack_contract"]).read_bytes())
    # Keep only the additive fragment. Paths such as SQL and the field
    # catalogue continue to resolve from the pinned base contract.
    keys = {
        "payload_format": "/payload_format",
        "target_raw_sha256": "/target_raw_sha256",
    }
    for side in ("base", "target"):
        for field in ("manifest_id", "receipt_id", "manifest_sha256", "sequence"):
            keys[f"{side}_{field}"] = f"/{side}/{field}"
    for field in ("installation_id", "account_id", "vehicle_id", "generation", "selected_car_id"):
        keys[field] = f"/source/{field}"
    numbers = {"generation", "selected_car_id", "base_sequence", "target_sequence"}
    rules = {
        "extends": "../1.4.0/physical-delta-pack-v1-contract.json",
        "format": contract["format"],
        "delta_metadata": {
            "table": "delta_metadata", "storage_class": "TEXT",
            "key_set": "exactly_once_no_other_keys",
            "value_forms": {
                "integer": "The integer in base 10 using ASCII digits, no leading zeroes except 0, no sign, fraction, exponent or whitespace.",
                "string": "The exact decoded string value from the admitted receipt, without JSON quoting, padding or normalisation.",
            },
            "bindings": {
                name: {"receipt_json_pointer": pointer, "form": "integer" if name in numbers else "string"}
                for name, pointer in keys.items()
            },
        },
    }
    receipt_path = "examples/changes-since-physical-changed-set.json"
    receipt = json.loads((folder / receipt_path).read_bytes())["receipt"]
    expected = {}
    for name, pointer in keys.items():
        value = receipt
        for component in pointer[1:].split("/"):
            value = value[component]
        expected[name] = str(value)
    return {
        "profile.json": profile, profile["pack_contract"]: rules,
        "examples/delta-metadata.json": expected,
        "cases.json": {
            "profile_id": profile["profile_id"], "receipt": f"../1.4.0/{receipt_path}",
            "pack": "../1.4.0/packs/physical-changed-set-v1.sqlite.zst",
            "metadata": "examples/delta-metadata.json",
            "cases": [
                {"id": "exact", "accepted": True},
                {"id": "missing", "remove": "base_manifest_id", "accepted": False},
                {"id": "extra", "set": {"unbound": "value"}, "accepted": False},
                {"id": "wrong-car", "set": {"selected_car_id": "2"}, "accepted": False},
                {"id": "padded-sequence", "set": {"base_sequence": "0" + expected["base_sequence"]}, "accepted": False},
                {"id": "wrong-storage-class", "set": {"generation": 1}, "accepted": False},
            ],
        },
    }


def case_files():
    """Restate every 1.4.0 case with complete inputs and the outcome its validator gives."""
    folder = parent("1.4.0")
    responses, packs = {}, {}
    for path in sorted((folder / "examples").glob("changes-since-physical-*.json")):
        example = json.loads(path.read_bytes())
        name = f"../1.4.0/examples/{path.name}"
        responses[example["fixture_id"]] = name
        if "receipt" in example:
            packs[name] = "../1.4.0/" + example["receipt"]["chunks"][0]["pack"]["object_name"]
    positive = "changes-since-physical-changed-set-v1"
    manifests = {
        "changes-since-physical-rebase-v1": "signed-full-manifest-43.json",
        "changes-since-physical-rebase-large-v1": "signed-full-manifest-43-large.json",
    }
    # 1.4.0 named no input for these three, and no validator can give the
    # outcome it recorded for the first: the format list is a required member.
    corrected = {
        "physical-changed-set-unsupported-client": {
            "request_remove": ["accepted_changed_set_formats"], "expected_errors": ["request violates 1.4 schema"]},
        "physical-changed-set-wrong-base": {"request_set": {"base_receipt_id": "receipt_other"}},
        "physical-changed-set-tampered-pack": {"pack_append_hex": "78"},
    }
    cases = []
    for original in json.loads((folder / "cases.json").read_bytes())["cases"]:
        fixture = original.get("response_fixture", positive)
        case = {"id": original["id"], "status": original["status"], "expected_errors": original["expected_errors"],
                "request": "../1.4.0/examples/changes-since-request-physical.json", "response": responses[fixture]}
        if original["status"] == 409:
            case["replacement_manifest"] = f"../1.4.0/examples/{manifests[fixture]}"
        else:
            case["pack"] = packs[responses[fixture]]
        cases.append({**case, **corrected.pop(original["id"], {})})
    if corrected:
        raise ValueError("a corrected case is not in the base profile")
    profile = descriptor("1.4.2", "1.4.0")
    profile["replaces_files"] = ["cases.json"]
    profile["case_inputs"] = {
        "request": "The file whose request member is sent. Remove the members in request_remove, then set those in request_set.",
        "response": "The file whose receipt (status 200) or hint (status 409) member is the body received for that request.",
        "pack": "The pack the receipt names. Append the bytes in pack_append_hex when the case has that member.",
        "replacement_manifest": "The exact manifest bytes the hint names.",
        "expected_errors": "Empty when a client admits the exchange. Otherwise the first check that fails, by the label the reference validator gives it. The labels are not on the wire.",
    }
    return {"profile.json": profile, "cases.json": {"profile_id": profile["profile_id"], "cases": cases}}


def fold_files():
    parent("1.5.0")
    profile = descriptor("1.5.1", "1.5.0")
    profile["replaces"] = ["/live_rules/live_fold_only_for"]
    profile["live_rules"] = {
        "publication": {
            "fits": "publish_one_step",
            "splittable": "split_into_consecutive_root_closed_steps",
            "single_root_closure_exceeds_limits": "fold_before_serving_new_head",
            "fold_rebase_reason": "head_changed",
        },
        "retention": {
            "without_fold": "retain_all_steps_of_current_head_from_1",
            "before_pruning_current_head": "fold_into_new_head",
            "fold_rebase_reason": "live_retention",
            "requires_oversized_root": False,
        },
        "prose": [
            "The single-root size exception applies only to publishing a live change. Split a splittable publication into consecutive closed steps.",
            "Independently, the Hub MUST retain all live steps for the current head from sequence 1 or fold them into a new head before pruning. A retention rebase MUST name a different head.",
            "Import, restore, high-water mark and regression handling remain governed by the base profile.",
        ],
    }
    cases = [
        {"id": "fits", "context": "publication", "closure": "fits", "expected": "publish_one_step"},
        {"id": "split", "context": "publication", "closure": "splittable", "expected": "split_into_consecutive_root_closed_steps"},
        {"id": "oversized-root", "context": "publication", "closure": "single_root_closure_exceeds_limits",
         "expected": "fold_before_serving_new_head", "reason": "head_changed"},
        {"id": "retain", "context": "retention", "prune": False, "expected": "retain_all_steps_of_current_head_from_1"},
        {"id": "prune", "context": "retention", "prune": True, "oversized_root": False,
         "expected": "fold_into_new_head", "reason": "live_retention"},
    ]
    return {"profile.json": profile, "cases.json": {"profile_id": profile["profile_id"], "cases": cases}}


def bundles():
    for version, generate in (("1.3.2", checkpoint_files), ("1.4.1", metadata_files),
                              ("1.4.2", case_files), ("1.5.1", fold_files)):
        files = {name: encode(value) for name, value in generate().items()}
        files["SHA256SUMS"] = "".join(f"{sha(files[n])}  {n}\n" for n in sorted(files)).encode()
        yield version, files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for version, files in bundles():
        out = ROOT / version
        if check:
            actual = {p.relative_to(out).as_posix(): p.read_bytes() for p in out.rglob("*") if p.is_file()}
            if files != actual:
                raise SystemExit(f"stale Hub sync correction {version}")
        else:
            for name, value in files.items():
                path = out / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(value)
        print(f"hub-sync-v1@{version} sha256={sha(files['SHA256SUMS'])}")


if __name__ == "__main__":
    main()
