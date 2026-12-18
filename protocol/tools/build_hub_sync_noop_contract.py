#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Publish the standalone schema 2.2 GET correction without changing 1.3.0."""
import argparse
import base64
import hashlib
import json

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

import build_hub_sync_profile as base

PROFILE = base.PROFILE.with_name("1.3.1")
PROFILE_ID = "hub-sync-v1@1.3.1"
PARENT = "f7e990ccf62f3b7462838d583777694819bfa63b5f71cf8a30e3ce4e39bf6013"
SIG = "x-teslatlas-manifest-signature"
COUNT = {"type": "integer", "minimum": 0, "maximum": 2**64 - 1}
DIGEST = {**base.DIGEST, "not": {"const": "0" * 64}}
TIME = {"type": ["integer", "null"], "minimum": -(2**63), "maximum": 2**63 - 1}
PATH = "/v1/vehicles/{vehicle_id}/sync/noop"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(value):
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def record(fields, optional=()):
    return {"type": "object", "properties": fields, "additionalProperties": False,
            "required": sorted(set(fields) - set(optional))}


def state_schema():
    witness = {
        "schema": {"const": "teslatlas-pg-source-witness-v1"},
        "selectedCarId": {"type": "integer", "minimum": 1, "maximum": 32767},
        "sourceTransaction": {"const": "read_only_repeatable_read_exported_snapshot"},
        "sourceRevision": {"type": "string", "pattern": "^[0-9a-f]{40}$"},
        "observedMigrationVersion": {**COUNT, "minimum": 1},
        "observedMigrationCount": {**COUNT, "minimum": 1},
        "headSequence": COUNT,
        **dict.fromkeys(("postgresSnapshotSha256", "pinnedMigrationSetSha256",
                         "sourceSchemaFingerprint", "sourceCaptureSha256",
                         "carIdentitySha256", "packSha256", "terminalCursorSha256"), DIGEST),
    }
    for side in ("source", "hub"):
        witness[side + "LogicalSha256"] = DIGEST
        for kind in ("", "Completed", "Open", "NullVersion", "EmptyVersion"):
            witness[side + kind + "RowCount"] = COUNT
        for kind in ("StartMin", "StartMax", "EndMin", "EndMax"):
            witness[side + kind + "PgUs"] = TIME
    fields = {
        "schema": {"const": "teslatlas-hub-schema-22-noop-v1"},
        "projection_schema": {"const": "2.2"},
        **dict.fromkeys(("installation_id", "account_id", "vehicle_id", "snapshot_id"), base.UUID),
        "generation": {**COUNT, "minimum": 1},
        "head_sequence": COUNT,
        "pack_sha256": DIGEST,
        "terminal_cursor": base.OPAQUE,
        "sourceWitness": {"$ref": "#/$defs/source_witness"},
    }
    return {"$schema": base.DRAFT, "title": "Standalone no-op state",
            **record(fields, optional=("sourceWitness",)),
            "$defs": {"source_witness": record(witness)}}


def openapi():
    def relative_refs(fields):
        ref = fields.get("$ref", "")
        if ref and not ref.startswith("#"):
            fields["$ref"] = "../1.3.0/" + ref
        return fields

    api = json.loads((base.PROFILE / "openapi.json").read_bytes(), object_hook=relative_refs)
    api["info"]["version"] = "1.3.1"
    get = api["paths"][PATH]["get"]
    get["parameters"].append({
        "in": "header", "name": base.SUPPORTED_SCHEMAS_HEADER, "required": True,
        "description": "Include 2.2 in the comma-separated list of up to 16 schema versions.",
        "schema": {"type": "string"}, "example": base.SUPPORTED_SCHEMAS_VALUE,
    })
    responses = get["responses"]
    cache = {"required": True, "schema": {"const": "no-store"}}
    responses["200"] = {
        "description": "State for one schema 2.2 snapshot. Verify the detached signature before use.",
        "x-max-body-bytes": base.MAX_RESPONSE_BYTES,
        "headers": {
            "Cache-Control": cache,
            SIG: {"required": True, "schema": base.SIGNATURE,
                  "description": "Standard base64 Ed25519 signature over the exact response bytes."},
        },
        "content": {"application/json": {"schema": {"$ref": "noop-state.schema.json"}}},
    }
    responses["404"] = {"description": "Unknown or inaccessible vehicle. A malformed ID has an empty body."}
    responses["406"]["headers"]["Cache-Control"] = cache
    responses["503"] = {"description": "Vehicle visibility is temporarily unavailable."}
    return api


def examples():
    # Public RFC 8032 vector, shared with the changes-since fixtures.
    key = Ed25519PrivateKey.from_private_bytes(base.FIXTURE_SIGNING_SEED)
    common = {
        "installation_id": "00000000-0000-4000-8000-000000000001",
        "account_id": "00000000-0000-4000-8000-000000000002",
        "vehicle_id": "00000000-0000-4000-8000-000000000003",
        "snapshot_id": "00000000-0000-4000-8000-000000000004",
        "generation": 1, "head_sequence": 42,
        "terminal_cursor": "tsp1." + "a" * 154 + "." + "b" * 64,
    }
    digest = "c" * 64
    state = {**common, "schema": "teslatlas-hub-schema-22-noop-v1",
             "projection_schema": "2.2", "pack_sha256": digest}
    schema = {"major": 2, "minor": 2}
    manifest = {
        **common, "protocol": {"major": 1, "minor": 0}, "schema": schema,
        "mode": "full_snapshot", "base_sequence": 42, "chunk_count": 1,
        "total_compressed_bytes": 4096, "total_uncompressed_bytes": 102400, "total_rows": 3,
        "chunks": [{
            "pack_id": "00000000-0000-4000-8000-000000000005",
            "snapshot_id": common["snapshot_id"], "ordinal": 0, "schema": schema,
            "format": "hub_projection_sqlite", "compression": "zstd",
            "relative_path": f"/v1/packs/sha256/{digest}.sqlite.zst", "sha256": digest,
            "compressed_bytes": 4096, "uncompressed_bytes": 102400, "row_count": 3,
            "sequence": {"from_exclusive": 42, "to_inclusive": 42}, "tables": ["car"],
        }],
    }
    outputs = {}
    headers = {}
    for name, value in (("state", state), ("manifest", manifest)):
        raw = json.dumps(value, separators=(",", ":")).encode()
        outputs[f"examples/{name}.json"] = raw
        headers[name] = {"cache-control": "no-store", "content-type": "application/json",
                         SIG: base64.b64encode(key.sign(raw)).decode()}
    outputs["cases.json"] = encode({
        "public_key_hex": base.FIXTURE_PUBLIC_KEY_BYTES.hex(), "vehicle_id": common["vehicle_id"],
        "headers": headers, "cases": ["paired-state", "empty-406", "missing-signature",
                                    "reserialised-state", "post-receipt", "other-vehicle"],
    })
    return outputs


def bundle():
    if sha((base.PROFILE / "SHA256SUMS").read_bytes()) != PARENT:
        raise ValueError("unexpected base profile")
    profile = {
        "profile_id": PROFILE_ID, "wire_profile_id": base.PROFILE_ID,
        "base_profile_sha256": PARENT, "method": "GET", "path": PATH,
        "body_schema": "noop-state.schema.json", "max_body_bytes": base.MAX_RESPONSE_BYTES,
        "signature": {"algorithm": "Ed25519", "encoding": "base64", "header": SIG,
                      "input": "exact_body_bytes", "key": "manifestPublicKey"},
        "manifest": {"selector": None, "schema": "2.2", "chunk_count": 1,
                     "match": ["installation_id", "account_id", "vehicle_id", "generation",
                               "snapshot_id", "head_sequence", "terminal_cursor"],
                     "pack_sha256": "chunks[0].sha256"},
    }
    files = {"profile.json": encode(profile), "openapi.json": encode(openapi()),
             "noop-state.schema.json": encode(state_schema()), **examples()}
    files["SHA256SUMS"] = "".join(f"{sha(files[n])}  {n}\n" for n in sorted(files)).encode()
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    files = bundle()
    if parser.parse_args().check:
        actual = {p.relative_to(PROFILE).as_posix(): p.read_bytes()
                  for p in PROFILE.rglob("*") if p.is_file()}
        if files != actual:
            raise SystemExit("stale Hub sync GET no-op contract")
    else:
        for name, value in files.items():
            path = PROFILE / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(value)
    print(PROFILE_ID + " sha256=" + sha(files["SHA256SUMS"]))


if __name__ == "__main__":
    main()
