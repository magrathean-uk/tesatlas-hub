# Provenance and independent-development record

## Purpose

This file records sources and treatment. It is **not** a blanket clean-room declaration.

## Original implementation

Tesatlas Hub is a Rust self-hosted collector, local store, sync service, CLI and platform controller maintained by MAGRATHEAN UK LTD.

## Interoperability modules

Modules that import from other vehicle-data software read that software's
PostgreSQL database through the standard database interface and handle its
published data formats. The manifest classifies these modules as
`IMPORT-COMPATIBILITY`, and they are reviewed before each release.

## Tesla Auth reference material

The sign-in window of the native macOS app adapted the endpoint constants, PKCE
authorization shape, `tesla://auth/callback` handling, China issuer routing,
and no-redirect 30-second token exchange from Tesla Auth `v0.15.0`, revision
`68da1f850e9cb87ac0e54c608d5a2e90d3ad1608` (MIT, © 2021 Adrian Kumpf).
The Wry/Tao GUI and Rust dependency graph were not bundled. The app is retired;
commit `ab14455d` is the last one that contains it. The Hub's own sign-in sends
the same public client values, callback address and scope, so the notice in
[third-party notices](third-party-notices.md#tesla-auth-oauth-flow) stays.

## Retired companion programs

Earlier source states built Tesla's `tesla-http-proxy`
(https://github.com/teslamotors/vehicle-command) and a modified Fleet Telemetry
receiver (https://github.com/teslamotors/fleet-telemetry), both Apache-2.0, as
separate programs for the macOS app, which is also retired. The current source contains neither the
patches nor the build of either program, and no package carries them. The
records for an earlier build are in the source commit it was built from.

## File classification

Every release file must be classified as:

- `MAGRATHEAN-ORIGINAL`
- `COMPANY-ASSIGNED-CONTRIBUTION`
- `IMPORT-COMPATIBILITY`
- `THIRD-PARTY`
- `GENERATED`
- `DATA-OR-FACTS`
- `UNKNOWN`

`UNKNOWN` blocks release.

The machine-readable baseline is `provenance-manifest.json`. It classifies
every path returned by `git ls-files` exactly once. Paths may be named
explicitly or by a directory- and file-type-bounded glob. Third-party,
generated and data/fact rules must record origin, licensing treatment and
release treatment.

Run:

```sh
python3 scripts/verify-provenance.py
```

The verifier fails on an unclassified file, an overlapping classification,
`UNKNOWN`, a stale path or glob, an undeclared class, or undocumented exception
metadata. `scripts/audit-dependencies.sh` runs this gate before dependency
audit. Its hermetic regression test is `scripts/test-provenance.sh`.

The labels are the repository's current administrative treatment. They are not
proof of authorship, employment scope, assignment, or a private deed.
`COMPANY-ASSIGNED-CONTRIBUTION` may be used only after file-specific title
evidence has been checked. No current manifest rule uses that class. A release
signer must verify authority and private records separately; the automated gate
does not attest those facts.

## Protectable expression

A file containing copied or adapted third-party code must keep that code's notices and licence.

Facts, methods, protocols and interfaces are assessed separately from expression. Compatibility alone is not a legal conclusion either way.

## Automated scans

Exact-blob, shared-string and similarity scans are evidence tools only.

- An empty result does not prove independent creation.
- An unavailable repository is not a passed scan.
- A non-match does not resolve non-literal copying.
- A match does not prove infringement.

Record tool version, inputs, hashes, exclusions and adjudication.

## High-priority paths

Review all interoperability, legacy authentication, Owner API, streaming and fixture paths before each release.

## Proprietary app boundary

No Hub implementation source may move into the proprietary app unless MAGRATHEAN UK LTD owns every relevant right or has a separate licence from every rightholder.

Shared protocol facts must be maintained separately from covered implementation.

## Baseline

The earlier legal review baseline was Hub `main` at
`a2b8431028abb8d84465196fceb0c951de901cee`. It is historical evidence, not a
claim that the current tree is unchanged. For a release candidate, run the
classification verifier against the exact signed-tag tree and bind that tree in
release evidence.
