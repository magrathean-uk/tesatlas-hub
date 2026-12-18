#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Describe the existing credential-store outage without replacing the wire profile."""
import argparse
import hashlib
import json
from pathlib import Path

PARENT = Path(__file__).resolve().parents[1] / "profiles/hub-http-v1/1.3.0"
PROFILE = PARENT.with_name("1.3.1")
BASE_DIGEST = "28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def documents():
    sums = (PARENT / "SHA256SUMS").read_bytes()
    if digest(sums) != BASE_DIGEST:
        raise ValueError("unexpected HTTP parent")
    for line in sums.decode("ascii").splitlines():
        expected, name = line.split("  ", 1)
        if digest((PARENT / name).read_bytes()) != expected:
            raise ValueError("changed HTTP parent member")
    resources = json.loads((PARENT / "resources.schema.json").read_bytes())
    schema = resources["$defs"]["ready"]
    schema["$schema"] = resources["$schema"]
    schema["$id"] = "urn:tesatlas:hub-http-v1:1.3.1:ready"
    reasons = schema["oneOf"][1]["properties"]["reason"]["enum"]
    reasons.append("credential_store_error")
    example = {"status": "not_ready", "reason": reasons[-1]}

    parent = json.loads((PARENT / "openapi.json").read_bytes())
    operation = parent["paths"]["/readyz"]
    for index, status in enumerate(("200", "503")):
        response = operation["get"]["responses"][status]
        response["content"]["application/json"]["schema"] = {"$ref": f"ready.schema.json#/oneOf/{index}"}
    api = {"openapi": parent["openapi"], "info": {"title": "Hub readiness", "version": "1.3.1"},
           "paths": {"/readyz": operation}}
    profile = {
        "profile_id": "hub-http-v1@1.3.1",
        "wire_profile_id": "hub-http-v1@1.3.0",
        "base_profile_sha256": BASE_DIGEST,
        "method": "GET", "path": "/readyz",
        "body_schema": "ready.schema.json",
        "examples": {"credential-store-error": "ready.schema.json#/oneOf/1"},
        "empty_503": "The handler budget expired. No body or content type.",
    }
    cases = [
        {"id": "ready", "status": 200, "json": {"status": "ready"}, "valid": True},
        {"id": "budget", "status": 503, "valid": True},
        {"id": "wrong-status", "status": 200, "json": example, "valid": False},
        {"id": "unknown-reason", "status": 503, "json": {**example, "reason": "unknown"}, "valid": False},
        {"id": "missing-reason", "status": 503, "json": {"status": "not_ready"}, "valid": False},
        {"id": "false-ready", "status": 503, "json": {"status": "ready"}, "valid": False},
    ]
    for reason in reasons:
        cases.append({"id": reason.replace("_", "-"), "status": 503,
                      "json": {"status": "not_ready", "reason": reason}, "valid": True})
    return {"profile.json": profile, "ready.schema.json": schema, "openapi.json": api,
            "cases.json": cases, "examples/credential-store-error.json": example}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    files = {name: (json.dumps(obj, indent=2, sort_keys=True) + "\n").encode()
             for name, obj in documents().items()}
    files["SHA256SUMS"] = "".join(f"{digest(files[name])}  {name}\n" for name in sorted(files)).encode()
    if args.check:
        actual = {path.relative_to(PROFILE).as_posix(): path.read_bytes()
                  for path in PROFILE.rglob("*") if path.is_file()}
        if actual != files:
            raise SystemExit("HTTP readiness correction differs")
    else:
        for name, data in files.items():
            path = PROFILE / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    print("hub-http-v1@1.3.1 sha256=" + digest(files["SHA256SUMS"]))


if __name__ == "__main__":
    main()
