# SPDX-License-Identifier: Apache-2.0
"""Check signed standalone GET state against the reader's signed snapshot."""
import base64
import binascii
from collections.abc import Mapping
import hashlib
import json
import re

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from jsonschema import Draft202012Validator, FormatChecker

try:
    from . import hub_sync
except ImportError:
    import hub_sync

PROFILE = hub_sync.PROFILE.with_name("1.3.1")
PROFILE_ID = "hub-sync-v1@1.3.1"
PROFILE_SHA256 = "ca6dd36078a867f1fb67a8198e9afdf93969bb5f0e327ba3fbb86939a38ea6be"
SIGNATURE = "x-teslatlas-manifest-signature"
ContractError = hub_sync.ContractError


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def load_profile(root=PROFILE):
    sums = (root / "SHA256SUMS").read_bytes()
    if digest(sums) != PROFILE_SHA256:
        raise ContractError("unknown GET no-op contract")
    actual = {p.relative_to(root).as_posix(): digest(p.read_bytes())
              for p in root.rglob("*") if p.is_file() and p != root / "SHA256SUMS"}
    if actual != {name: sha for sha, name in (s.split("  ") for s in sums.decode().splitlines())}:
        raise ContractError("GET no-op profile files differ")
    profile = hub_sync.strict_json((root / "profile.json").read_bytes())
    parent = hub_sync.load_profile(root.with_name("1.3.0"))
    if profile["base_profile_sha256"] != parent["profile_sha256"]:
        raise ContractError("GET no-op parent differs")
    return profile


def _headers(headers):
    pairs = headers.items() if isinstance(headers, Mapping) else headers
    result = {}
    for name, value in pairs:
        field = name.lower()
        if field in ("cache-control", "content-type", SIGNATURE):
            if field in result or not isinstance(value, str):
                raise ContractError("ambiguous response header")
            result[field] = value
    if result.get("cache-control") != "no-store":
        raise ContractError("no-store required")
    return result


def _signed(fields, raw, key, limit):
    if fields.get("content-type") != "application/json" or not isinstance(raw, bytes) or len(raw) > limit:
        raise ContractError("expected bounded JSON bytes")
    try:
        signature = base64.b64decode(fields[SIGNATURE], validate=True)
        if len(signature) != 64 or base64.b64encode(signature).decode() != fields[SIGNATURE]:
            raise ValueError
        key.verify(signature, raw)
        value = hub_sync.strict_json(raw.decode("utf-8"))
        if not isinstance(value, dict):
            raise ValueError
        return value
    except (InvalidSignature, KeyError, ValueError, binascii.Error, RecursionError):
        raise ContractError("invalid signed JSON response") from None


def _witness(state):
    w = state["sourceWitness"]
    if (w["packSha256"] != state["pack_sha256"] or w["headSequence"] != state["head_sequence"]
            or w["terminalCursorSha256"] != digest(state["terminal_cursor"].encode())):
        raise ContractError("source witness identifies another head")
    if any(w["source" + key[3:]] != value for key, value in w.items() if key.startswith("hub")):
        raise ContractError("source witness summaries differ")
    rows, completed = w["sourceRowCount"], w["sourceCompletedRowCount"]
    if (completed + w["sourceOpenRowCount"] != rows or
            w["sourceNullVersionRowCount"] + w["sourceEmptyVersionRowCount"] > rows):
        raise ContractError("inconsistent witness counts")
    for name, count in (("Start", rows), ("End", completed)):
        lo, hi = (w[f"source{name}{edge}PgUs"] for edge in ("Min", "Max"))
        if count and (lo is None or hi is None or lo > hi) or not count and (lo, hi) != (None, None):
            raise ContractError("inconsistent witness bounds")


def _check_pair(state, manifest, match, vehicle_id):
    # This checks the binding to an already admitted legacy snapshot. Full pack
    # validation and pin management remain the caller's responsibility.
    if state["vehicle_id"] != vehicle_id or any(
        type(manifest.get(k)) is not type(state[k]) or manifest[k] != state[k] for k in match
    ):
        raise ContractError("state does not identify the selected snapshot")
    if any(state[k] == "00000000-0000-0000-0000-000000000000" for k in match if k.endswith("_id")):
        raise ContractError("empty snapshot identity")
    chunks = manifest.get("chunks")
    if (manifest.get("schema") != {"major": 2, "minor": 2} or manifest.get("mode") != "full_snapshot"
            or type(manifest.get("chunk_count")) is not int or manifest["chunk_count"] != 1
            or not isinstance(chunks, list) or len(chunks) != 1 or not isinstance(chunks[0], dict)
            or chunks[0].get("schema") != manifest["schema"]
            or chunks[0].get("snapshot_id") != state["snapshot_id"]
            or chunks[0].get("sha256") != state["pack_sha256"]):
        raise ContractError("state does not identify a single schema 2.2 pack")
    if "sourceWitness" in state:
        _witness(state)


def validate_response(status, headers, raw, *, vehicle_id, public_key_hex, manifest_headers, manifest_raw):
    """Return verified state or None for an empty unavailable response. No network access."""
    fields = _headers(headers)
    if status == 406 and raw == b"" and SIGNATURE not in fields:
        return None
    if status != 200 or not isinstance(public_key_hex, str) or not re.fullmatch("[a-f0-9]{64}", public_key_hex):
        raise ContractError("unexpected GET no-op response or missing key pin")
    profile = load_profile()
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(public_key_hex))
    limit = profile["max_body_bytes"]
    state = _signed(fields, raw, key, limit)
    schema = hub_sync.strict_json((PROFILE / profile["body_schema"]).read_bytes())
    # JSON Schema treats 1.0 as an integer. The wire uses integer tokens.
    parts = [state, state.get("sourceWitness")]
    if any(isinstance(x, float) for part in parts if isinstance(part, dict) for x in part.values()):
        raise ContractError("invalid state number")
    if not Draft202012Validator(schema, format_checker=FormatChecker()).is_valid(state):
        raise ContractError("invalid standalone no-op state")
    manifest = _signed(_headers(manifest_headers), manifest_raw, key, limit)
    _check_pair(state, manifest, profile["manifest"]["match"], vehicle_id)
    return state


def run_fixture_cases():
    load_profile()
    cases = hub_sync.strict_json((PROFILE / "cases.json").read_bytes())
    state = (PROFILE / "examples/state.json").read_bytes()
    manifest = (PROFILE / "examples/manifest.json").read_bytes()
    paired = dict(vehicle_id=cases["vehicle_id"], public_key_hex=cases["public_key_hex"],
                  manifest_headers=cases["headers"]["manifest"], manifest_raw=manifest)
    headers = cases["headers"]["state"]
    empty = {"cache-control": "no-store"}
    post = hub_sync.strict_json((hub_sync.PROFILE / "examples/sync-noop-signed.json").read_bytes())
    inputs = {
        "paired-state": (200, headers, state, paired),
        "empty-406": (406, empty, b"", paired),
        "missing-signature": (200, {k: v for k, v in headers.items() if k != SIGNATURE}, state, paired),
        "reserialised-state": (200, headers, state + b"\n", paired),
        "post-receipt": (200, headers, json.dumps(post["receipt"]).encode(), paired),
        "other-vehicle": (200, headers, state, dict(paired, vehicle_id="00000000-0000-4000-8000-000000000099")),
    }
    for name in cases["cases"]:
        status, fields, body, args = inputs[name]
        expected = [] if name in ("paired-state", "empty-406") else ["refused"]
        try:
            result = validate_response(status, fields, body, **args)
            errors = [] if (result is None) == (status == 406) else ["wrong result"]
        except ContractError:
            errors = ["refused"]
        yield {"case_id": name, "fixture_ids": [name], "passed": errors == expected,
               "errors": errors, "expected_errors": expected}
