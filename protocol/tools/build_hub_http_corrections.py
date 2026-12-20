#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the hub-http-v1@1.3.2 and hub-http-v1@1.4.1 correction supplements.

Both supplements are versioned corrections. They never edit a published profile:
every base member is read, digest-checked and left untouched, and the wire
negotiation of the Hub does not change.

* hub-http-v1@1.3.2 (wire profile hub-http-v1@1.3.0) scopes the legacy sync
  instructions, states the additive claim-request policy and gives /readyz a
  distinct 200 body and a distinct 503 body (including the empty timeout).
  It is compatible with the hub-http-v1@1.3.1 readiness addendum.
* hub-http-v1@1.4.1 (wire profile hub-http-v1@1.4.0) adds the negotiated drive
  page schema that requires elevation_coverage on every item.

Usage: build_hub_http_corrections.py [--check]
Only the standard library is used. Output is deterministic.
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "profiles/hub-http-v1"
OUT_132 = ROOT / "1.3.2"
OUT_141 = ROOT / "1.4.1"

# SHA-256 of each pinned SHA256SUMS file (which in turn binds every member).
BASE_130 = "28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221"
SUPP_131 = "d7a0d695a7286f9497e512d0e4dbea0894d094c64abae36e4a21c9e445d53766"
BASE_140 = "1ecd37c1bc00f17aae00fcda0325b318153cfa61cd91cdbc5e519457b86cd0c2"

AUTH_ID = "urn:tesatlas:hub-http-v1:1.3.2:auth"
READY_ID = "urn:tesatlas:hub-http-v1:1.3.2:ready"
PAGE_ID = "urn:tesatlas:hub-http-v1:1.4.1:drives-page"
SCOPING_ID = "urn:tesatlas:hub-http-v1:1.3.2:sync-scoping"
DIALECT = "https://json-schema.org/draft/2020-12/schema"
PROFILE_HEADER = "x-teslatlas-http-profile"
SYNC_PROFILE_HEADER = "x-teslatlas-sync-profile"
SCHEMAS_HEADER = "x-teslatlas-supported-schemas"
SIGNATURE_HEADER = "x-teslatlas-manifest-signature"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pinned(directory, expected):
    """Read a published directory, check its SHA256SUMS and every member."""
    sums = (directory / "SHA256SUMS").read_bytes()
    if digest(sums) != expected:
        raise ValueError(f"unexpected {directory.name} SHA256SUMS")
    for line in sums.decode("ascii").splitlines():
        want, name = line.split("  ", 1)
        if digest((directory / name).read_bytes()) != want:
            raise ValueError(f"changed {directory.name} member {name}")
    return lambda name: json.loads((directory / name).read_bytes())


def pointer_set(document, pointer, value):
    parts = pointer.lstrip("/").split("/")
    for part in parts[:-1]:
        document = document[int(part)] if isinstance(document, list) else document[part]
    document[parts[-1]] = value


# ---------------------------------------------------------------- hub-http-v1@1.3.2

def claim_schema(base_auth):
    claim_request = copy.deepcopy(base_auth["$defs"]["claim_request"])
    if claim_request.pop("additionalProperties") is not False:
        raise ValueError("unexpected claim_request base")
    claim_request["additionalProperties"] = True
    claim_request["description"] = (
        "The Hub reads secret and device_name. Other request members are ignored. "
        "Clients MAY send metadata within the existing 4096-byte request limit and "
        "MUST NOT rely on the Hub storing, returning or acting on it. Validation of "
        "the two required fields and the normal consumption of a valid invitation are unchanged."
    )
    return {"$schema": DIALECT, "$id": AUTH_ID, "$defs": {"claim_request": claim_request}}


def ready_schema(reasons):
    return {
        "$schema": DIALECT,
        "$id": READY_ID,
        "$defs": {
            "ready_200": {
                "description": "The only 200 body. A 200 never carries a reason.",
                "properties": {"status": {"const": "ready", "type": "string"}, "reason": False},
                "required": ["status"],
                "type": "object",
            },
            "not_ready_503": {
                "description": "The only 503 body that has content. It is application/json.",
                "properties": {
                    "reason": {"enum": list(reasons)},
                    "status": {"const": "not_ready", "type": "string"},
                },
                "required": ["status", "reason"],
                "type": "object",
            },
        },
    }


def ready_openapi():
    no_store = {"Cache-Control": {"required": True, "schema": {"const": "no-store", "type": "string"}}}
    return {
        "openapi": "3.1.0",
        "info": {"title": "Hub readiness", "version": "1.3.2"},
        "paths": {"/readyz": {"get": {
            "operationId": "ready",
            "parameters": [],
            "security": [],
            "responses": {
                "200": {
                    "description": "Ready. The body is application/json with status ready and no reason.",
                    "headers": no_store,
                    "content": {"application/json": {"schema": {"$ref": "ready.schema.json#/$defs/ready_200"}}},
                },
                "503": {
                    "description": (
                        "Not ready. Either an application/json body with status not_ready and a reason "
                        "(Cache-Control no-store), or, when the handler time budget expired, an empty body "
                        "with no Content-Type. A 503 never carries status ready and a 200 never carries "
                        "status not_ready."
                    ),
                    "content": {"application/json": {"schema": {"$ref": "ready.schema.json#/$defs/not_ready_503"}}},
                    "x-empty-body-allowed": True,
                    "x-empty-body-has-content-type": False,
                },
            },
        }}},
    }


def ready_cases(reasons):
    cases = [
        {"id": "ready-200", "status": 200, "content_type": "application/json",
         "json": {"status": "ready"}, "valid": True},
        {"id": "timeout-503-empty", "status": 503, "empty": True, "valid": True},
        {"id": "ready-200-with-reason", "status": 200, "content_type": "application/json",
         "json": {"status": "ready", "reason": "collector_stale"}, "valid": False},
        {"id": "not-ready-on-200", "status": 200, "content_type": "application/json",
         "json": {"status": "not_ready", "reason": "collector_stale"}, "valid": False},
        {"id": "empty-200", "status": 200, "empty": True, "valid": False},
        {"id": "ready-on-503", "status": 503, "content_type": "application/json",
         "json": {"status": "ready"}, "valid": False},
        {"id": "not-ready-missing-reason", "status": 503, "content_type": "application/json",
         "json": {"status": "not_ready"}, "valid": False},
        {"id": "not-ready-unknown-reason", "status": 503, "content_type": "application/json",
         "json": {"status": "not_ready", "reason": "unknown"}, "valid": False},
        {"id": "empty-503-with-content-type", "status": 503, "empty": True,
         "content_type": "application/json", "valid": False},
        {"id": "empty-object-503", "status": 503, "content_type": "application/json",
         "json": {}, "valid": False},
        {"id": "other-status", "status": 500, "content_type": "application/json",
         "json": {"status": "not_ready", "reason": "collector_stale"}, "valid": False},
    ]
    for reason in reasons:
        cases.append({"id": "not-ready-" + reason.replace("_", "-"), "status": 503,
                      "content_type": "application/json",
                      "json": {"status": "not_ready", "reason": reason}, "valid": True})
    return cases


SCOPING_DEFS = {
    "request_headers": {
        "description": "Header values keyed by lower-case name. A header listed once has one value.",
        "type": "object",
        "additionalProperties": {"type": "string"},
    },
}


def scoping_schema():
    return {
        "$schema": DIALECT,
        "$id": SCOPING_ID,
        "$defs": {
            "case": {
                "type": "object",
                "required": ["id", "request_headers", "selection", "manifest_signature", "valid"],
                "properties": {
                    "id": {"type": "string", "minLength": 1},
                    "request_headers": {"$ref": "#/$defs/request_headers"},
                    "selection": {"enum": ["legacy", "current", "unsupported"]},
                    "manifest_signature": {"enum": ["header", "embedded", "none"]},
                    "valid": {"type": "boolean"},
                },
                "allOf": [
                    {"if": {"properties": {"selection": {"const": "legacy"}}},
                     "then": {"properties": {"manifest_signature": {"const": "header"}}}},
                    {"if": {"properties": {"selection": {"const": "current"}}},
                     "then": {"properties": {"manifest_signature": {"const": "embedded"}}}},
                    {"if": {"properties": {"selection": {"const": "unsupported"}}},
                     "then": {"properties": {"manifest_signature": {"const": "none"}}}},
                ],
            },
            **SCOPING_DEFS,
        },
    }


def sync_scoping():
    return {
        "profile_id": "hub-http-v1@1.3.2",
        "corrects": "hub-http-v1@1.3.0 sync-regression.json (manifest and schema_2_2.delivery)",
        "selector": {
            "header": SYNC_PROFILE_HEADER,
            "legacy": "The request carries no x-teslatlas-sync-profile header at all.",
            "current": (
                "The request carries exactly one x-teslatlas-sync-profile header whose value is a "
                "hub-sync-v1 profile id the Hub selects (for example hub-sync-v1@1.3.0 or "
                "hub-sync-v1@1.4.0) and exactly one x-teslatlas-supported-schemas header whose value "
                "is exactly 2.1,2.2."
            ),
            "unsupported": (
                "The header is present but not a current selection (an unknown value, a repeated "
                "header, or supported schemas other than exactly 2.1,2.2). The manifest answers an "
                "empty 406 with Cache-Control no-store. No manifest is returned."
            ),
        },
        "legacy_only": {
            "manifest_signature": (
                "x-teslatlas-manifest-signature is an Ed25519 signature over the exact downloaded "
                "body bytes, verified with discovery manifestPublicKey before the body is parsed."
            ),
            "schema_2_2_delivery": (
                "Full snapshots only. An explicit x-teslatlas-supported-schemas header naming 2.2 is "
                "required, and delta-v2 is not requested for schema 2.2."
            ),
            "applies_to": ["GET /v1/vehicles/{vehicle_id}/sync/manifest without x-teslatlas-sync-profile"],
        },
        "current": {
            "manifest_signature": (
                "The manifest carries no x-teslatlas-manifest-signature header. It is a signed "
                "control document. Its signature member holds an Ed25519 signature over the JCS "
                "canonical payload, checked as the selected hub-sync-v1 profile defines."
            ),
            "delivery": "Follow the delivery rules of the selected hub-sync-v1 profile.",
            "applies_to": ["GET /v1/vehicles/{vehicle_id}/sync/manifest with a current selection"],
        },
        "not_profile_selected": {
            "route": "GET /v1/vehicles/{vehicle_id}/sync/noop",
            "rule": (
                "The no-op route does not read x-teslatlas-sync-profile. Its signed answer keeps the "
                "x-teslatlas-manifest-signature header, and its unavailable answer stays the unsigned "
                "empty 406 with Cache-Control no-store, for every client."
            ),
        },
        "pack": "Pack verification and resumption in the 1.3.0 appendix are unchanged and not scoped by this file.",
        "unchanged": "Every 1.3.0 sync status, route and byte rule not named above.",
    }


def scoping_cases():
    both = {SCHEMAS_HEADER: "2.1,2.2"}

    def case(cid, headers, selection, signature, valid=True):
        return {"id": cid, "request_headers": headers, "selection": selection,
                "manifest_signature": signature, "valid": valid}

    return [
        case("legacy-no-selector", {}, "legacy", "header"),
        case("legacy-schema-2-2-only", {SCHEMAS_HEADER: "2.2"}, "legacy", "header"),
        case("current-hub-sync-1-3-0", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.3.0", **both}, "current", "embedded"),
        case("current-hub-sync-1-4-0", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.4.0", **both}, "current", "embedded"),
        case("unsupported-selector-value", {SYNC_PROFILE_HEADER: "hub-sync-v1@0.0.0", **both}, "unsupported", "none"),
        case("unsupported-current-without-2-1", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.3.0", SCHEMAS_HEADER: "2.2"},
             "unsupported", "none"),
        case("unsupported-current-without-schemas", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.3.0"}, "unsupported", "none"),
        case("negative-current-with-header-signature", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.3.0", **both},
             "current", "header", valid=False),
        case("negative-legacy-with-embedded-signature", {}, "legacy", "embedded", valid=False),
        case("negative-legacy-selector-present", {SYNC_PROFILE_HEADER: "hub-sync-v1@1.3.0", **both},
             "legacy", "header", valid=False),
        case("negative-unsupported-signed", {SYNC_PROFILE_HEADER: "hub-sync-v1@0.0.0", **both},
             "unsupported", "header", valid=False),
    ]


def build_132():
    base = pinned(ROOT / "1.3.0", BASE_130)
    addendum = pinned(ROOT / "1.3.1", SUPP_131)
    reasons = addendum("ready.schema.json")["oneOf"][1]["properties"]["reason"]["enum"]
    if reasons[-1] != "credential_store_error" or len(reasons) != 7:
        raise ValueError("unexpected readiness reasons")
    claim_example = {"device_name": "Synthetic phone", "secret": "synthetic-secret",
                     "client_metadata": {"app_build": "1", "note": None}, "future_flag": True}
    profile = {
        "profile_id": "hub-http-v1@1.3.2",
        "wire_profile_id": "hub-http-v1@1.3.0",
        "kind": "correction supplement",
        "license": "Apache-2.0",
        "base_profile_sha256": BASE_130,
        "supplements": {"hub-http-v1@1.3.1": {
            "relation": "Retains the 1.3.1 readiness reasons.",
            "sha256sums_sha256": SUPP_131}},
        "negotiation": "None. This supplement preserves every served request, header, route and status.",
        "corrections": {
            "claim_request": {"schema": "auth.schema.json#/$defs/claim_request",
                              "max_request_bytes": base("profile.json")["max_claim_request_bytes"],
                              "example": "examples/claim-request-additive.json",
                              "policy": "The Hub ignores unknown members. All members count towards the request size limit."},
            "sync_scoping": {"document": "sync-scoping.json", "schema": "sync-scoping.schema.json",
                             "cases": "sync-scoping-cases.json",
                             "policy": "The 1.3.0 header-signature and full-snapshot instructions apply to legacy requests only."},
            "readiness": {"schema": "ready.schema.json", "openapi": "openapi.json", "cases": "cases.json",
                          "policy": "200 and 503 have distinct bodies. A timeout 503 is empty with no Content-Type."},
        },
        "additive_policy": base("profile.json")["additive_policy"],
        "unchanged": ["Every other hub-http-v1@1.3.0 file, route, schema, example and status set."],
    }
    docs = {
        "profile.json": profile,
        "auth.schema.json": claim_schema(base("auth.schema.json")),
        "examples/claim-request-additive.json": claim_example,
        "sync-scoping.json": sync_scoping(),
        "sync-scoping.schema.json": scoping_schema(),
        "sync-scoping-cases.json": scoping_cases(),
        "ready.schema.json": ready_schema(reasons),
        "openapi.json": ready_openapi(),
        "cases.json": ready_cases(reasons),
        "examples/ready-200.json": {"status": "ready"},
        "examples/not-ready-503.json": {"reason": "collector_stale", "status": "not_ready"},
    }
    return docs


# ---------------------------------------------------------------- hub-http-v1@1.4.1

def page_schema(resources, coverage):
    # Bundle the pinned transitive definitions for offline OpenAPI clients.
    # No URN registry is required to validate a negotiated page.
    original = resources["$defs"]
    definitions = copy.deepcopy(coverage["$defs"])
    definitions["drive_1_4_0"]["allOf"][0] = {"$ref": "#/$defs/drive"}
    for key in ("drive", "address_provenance"):
        definitions[key] = original[key]
    page = copy.deepcopy(original["drives"])
    page["description"] = "Every item on a negotiated page must include elevation_coverage."
    page["properties"]["items"]["items"] = {"$ref": "#/$defs/drive_1_4_0"}
    definitions["drives_page_1_4_0"] = page
    return {"$schema": DIALECT, "$id": PAGE_ID, "$defs": definitions}


def page_openapi(base_openapi):
    drives = copy.deepcopy(base_openapi["paths"]["/v1/vehicles/{vehicle_id}/drives"]["get"])
    drives["description"] = ("The request that selects hub-http-v1@1.4.0. Without the header, or with any "
                             "other value or more than one value, the response is the hub-http-v1@1.3.0 page.")
    drives["parameters"].append({
        "in": "header", "name": PROFILE_HEADER, "required": True,
        "description": "Exactly one header whose value is exactly hub-http-v1@1.4.0.",
        "schema": {"const": "hub-http-v1@1.4.0", "type": "string"}})
    drives["responses"]["200"]["content"]["application/json"]["schema"] = {
        "$ref": "drives-page.schema.json#/$defs/drives_page_1_4_0"}
    for code, response in drives["responses"].items():
        if code != "200" and "content" in response:
            response["content"]["application/json"]["schema"] = {"$ref": "../1.3.0/errors.schema.json"}
    return {"openapi": base_openapi["openapi"],
            "info": {"title": "Hub negotiated drive page", "version": "1.4.1"},
            "paths": {"/v1/vehicles/{vehicle_id}/drives": {"get": drives}}}


def page_example(drive):
    items = []
    spec = [(201, "complete", 20, 5), (202, "partial", 7, 3), (203, "unknown", None, None)]
    for drive_id, coverage, ascent, descent in spec:
        item = copy.deepcopy(drive)
        item.update(id=drive_id, elevation_coverage=coverage, ascent=ascent, ascent_m=ascent,
                    descent=descent, descent_m=descent)
        items.append(item)
    return {"items": items, "next_cursor": None}


def page_cases():
    sample = "examples/drives-page.json"
    cases = [
        {"id": "page-every-item-covered", "base": sample, "valid": True},
        {"id": "page-empty", "base": sample, "mutations": [{"op": "set", "path": "/items", "value": []}], "valid": True},
        {"id": "page-with-next-cursor", "base": sample,
         "mutations": [{"op": "set", "path": "/next_cursor", "value": "tqp1.opaque"}], "valid": True},
        {"id": "page-unknown-member-tolerated", "base": sample,
         "mutations": [{"op": "set", "path": "/items/0/future_member", "value": 1}], "valid": True},
        {"id": "negative-first-item-lacks-coverage", "base": sample,
         "mutations": [{"op": "delete", "path": "/items/0/elevation_coverage"}], "valid": False},
        {"id": "negative-last-item-lacks-coverage", "base": sample,
         "mutations": [{"op": "delete", "path": "/items/2/elevation_coverage"}], "valid": False},
        {"id": "negative-null-coverage", "base": sample,
         "mutations": [{"op": "set", "path": "/items/1/elevation_coverage", "value": None}], "valid": False},
        {"id": "negative-unknown-coverage-value", "base": sample,
         "mutations": [{"op": "set", "path": "/items/1/elevation_coverage", "value": "full"}], "valid": False},
        {"id": "negative-1-3-0-page", "base": sample,
         "mutations": [{"op": "delete", "path": f"/items/{i}/elevation_coverage"} for i in range(3)], "valid": False},
        {"id": "negative-missing-next-cursor", "base": sample,
         "mutations": [{"op": "delete", "path": "/next_cursor"}], "valid": False},
        {"id": "negative-items-not-array", "base": sample,
         "mutations": [{"op": "set", "path": "/items", "value": {}}], "valid": False},
    ]
    return {"cases": cases, "schema": "drives-page.schema.json#/$defs/drives_page_1_4_0",
            "max_items": 500,
            "negotiation": [
                {"id": "page-selected", "request_headers": {PROFILE_HEADER: ["hub-http-v1@1.4.0"]}, "page": "1.4.1"},
                {"id": "page-no-header", "request_headers": {}, "page": "1.3.0"},
                {"id": "page-other-value", "request_headers": {PROFILE_HEADER: ["hub-http-v1@1.3.0"]}, "page": "1.3.0"},
                {"id": "page-repeated-header",
                 "request_headers": {PROFILE_HEADER: ["hub-http-v1@1.4.0", "hub-http-v1@1.4.0"]}, "page": "1.3.0"},
            ]}


def build_141(files_132):
    base = pinned(ROOT / "1.4.0", BASE_140)
    base13 = pinned(ROOT / "1.3.0", BASE_130)
    drive = json.loads((ROOT / "1.4.0/examples/drive.json").read_bytes())
    profile = {
        "profile_id": "hub-http-v1@1.4.1",
        "wire_profile_id": "hub-http-v1@1.4.0",
        "kind": "correction supplement",
        "license": "Apache-2.0",
        "base_profile_sha256": BASE_140,
        "supplements": {
            "hub-http-v1@1.3.0": {"relation": "base of 1.4.0", "sha256sums_sha256": BASE_130},
            "hub-http-v1@1.3.2": {"relation": "Companion profile with independent corrections.",
                                  "sha256sums_sha256": digest(files_132["SHA256SUMS"])},
        },
        "negotiation": ("Unchanged from hub-http-v1@1.4.0: the request header x-teslatlas-http-profile, exactly one "
                        "value, exactly hub-http-v1@1.4.0. This supplement changes no request, header, route or status."),
        "corrections": {"drives_page": {
            "schema": "drives-page.schema.json#/$defs/drives_page_1_4_0",
            "openapi": "openapi.json", "example": "examples/drives-page.json", "cases": "cases.json",
            "policy": ("A negotiated page has items (at most 500, as in 1.3.0), each a 1.4.0 drive item with "
                       "elevation_coverage, and next_cursor as in 1.3.0. A client MUST reject a negotiated page "
                       "with an item that lacks elevation_coverage.")}},
        "additive_policy": base("profile.json")["additive_policy"],
        "unchanged": ["Every hub-http-v1@1.4.0 file, the single-drive route and the 1.3.0 page."],
    }
    docs = {
        "profile.json": profile,
        "drives-page.schema.json": page_schema(base13("resources.schema.json"),
                                                base("drive-elevation-coverage.schema.json")),
        "openapi.json": page_openapi(base13("openapi.json")),
        "examples/drives-page.json": page_example(drive),
        "cases.json": page_cases(),
    }
    return docs


# ---------------------------------------------------------------- output

def render(docs):
    files = {name: (json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode("utf-8")
             for name, obj in docs.items()}
    files["SHA256SUMS"] = "".join(f"{digest(files[n])}  {n}\n" for n in sorted(files)).encode("ascii")
    return files


def build():
    files_132 = render(build_132())
    return files_132, render(build_141(files_132))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    bundles = dict(zip((OUT_132, OUT_141), build()))
    for target, files in bundles.items():
        if args.check:
            actual = {p.relative_to(target).as_posix(): p.read_bytes() for p in target.rglob("*") if p.is_file()} \
                if target.is_dir() else {}
            if actual != files:
                raise SystemExit(f"{target.name} differs from the generator")
        else:
            for name, data in files.items():
                path = target / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
        print(f"hub-http-v1@{target.name} sha256={digest(files['SHA256SUMS'])}")


if __name__ == "__main__":
    main()
