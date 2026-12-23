# Teslatlas Hub initial read-only assessment

**Assessment date:** 2026-09-08  
**Checkout:** `hub/main`, `7fe8cb202c0eb7e291901a9b719d3fbe65c675bc`  
**Scope:** initial read-only snapshot of the current Hub source, packaging,
operator documentation, compatibility ledger, and product plans.

This document is a development snapshot, not a product acceptance record. The
checkout is intentionally dirty and unrelated changes remain preserved. A
source feature, package-shape check, or synthetic adapter result is source or
candidate evidence only; it does not prove installed-host, live TeslaMate, or
production acceptance.

## Authority and current snapshot

The current planning authority is the root
[`MASTER_PLAN.md`](../MASTER_PLAN.md) and
[`PRODUCT_SPEC.md`](../PRODUCT_SPEC.md). The sole active Hub product plan is
the Hub canonical
[`PLAN.md`](../../../hub/docs/development/PLAN.md). The Hub compatibility
ledger at
[`execution-state.json`](../../../hub/docs/compatibility/execution-state.json)
records current state and counters; it is not a replacement for the plans.

The older `docs/superpowers/plans/` material, archived assessments, release
notes, and retained receipts are historical or source-evidence inputs. They
must be reconciled to the root authority and current source before being used
for a support or completion claim.

Hub is a substantial Rust 2026.36.2 product with a Swift/AppKit macOS control
application, SQLite storage, native service integrations, and source-built
companion bootstrap tooling. The source has a credible local build shape, but
it is not an accepted multi-platform product release. The authoritative ledger
records `0/21` installed cells, `0/444` required case slots, and `0/10`
cohorts. Those counters remain pending until the formal final acceptance.

## Product capabilities present in source

- Owner API collection with bounded discovery, refresh fencing, backoff, and
  Tesla streaming support.
- Fleet API setup and Fleet Telemetry ingestion, including separation of the
  public TLS listener from the private loopback ingestion boundary.
- Optional Edge pull and delivery paths.
- SQLite catalogue and observation storage with encrypted credentials, raw
  observations, open-session/lifecycle state, and materialized drive, charge,
  state, position, and update data.
- Durable sync lineage, signed manifests, immutable packs, outboxes, pairing
  and device bearer management, and recovery metadata.
- Public health/readiness/discovery routes, pairing claim/rotation, vehicle and
  history routes, signed sync manifests/no-ops/packs, and a private Fleet
  Telemetry route.
- CLI paths for `init`, `bootstrap`, Owner-token `setup`, `setup-fleet`, Fleet
  Telemetry configuration, `doctor`, `status`, `teslamate-check`, `preflight`,
  `serve`, bounded `observe`, service controls, pairing, repair,
  backup/verification/restore, recovery-credential export/restore, and
  companion install/update/status/rollback/dry-run.
- Read-only TeslaMate compatibility checks and selected-car migration with
  bounded PostgreSQL staging, source watermarks, open-session cutover
  reconciliation, projections, direct/full snapshots, successor deltas, and
  an explicitly controlled charge-cost write-back path.

The command surface marks vehicle actions and TeslaMate write-back as explicit
operations. Source tests cover lock admission, bounded inputs, cleanup,
credential handling, data recovery, and route isolation, but those tests do
not replace the integrated user journey or passive collection evidence.

## Target and toolchain floor

The Rust package declares edition 2024, Rust 1.98, AGPL-3.0-only, and version
2026.36.2 in [`Cargo.toml`](../../../hub/Cargo.toml). The native macOS project
declares macOS 13.0, Apple arm64, Swift 5.0, and marketing version 2026.36.2
in [`project.yml`](../../../hub/macos/TeslatlasHubApp/project.yml).

The supported floor is Apple-silicon macOS 13+ and Debian 13 amd64/arm64.
The macOS helper chain pins Go 1.27.0 and checks that the selected Go
installation matches the reviewed helper evidence. Local ARM64 development
guests are preparation environments, not installed acceptance. Windows, NAS,
and general native Docker Desktop support are not claims; Docker Desktop on
Apple silicon is a separate Linux-runtime test lane.

## Current delivery routes

### macOS

[`build-macos-app.sh`](../../../hub/scripts/build-macos-app.sh) builds the Rust
service, Go helpers, AppKit application, embedded service package, and a
combined unsigned/unnotarised arm64 installer. The service-only builder
([`build-macos-service-package.sh`](../../../hub/scripts/build-macos-service-package.sh))
exists as a packaging input, but the user-facing flow currently delivers one
combined app-plus-service package. User-selectable variants for core, Legacy,
Fleet, or companion combinations are not complete.

The package scripts enforce binary identity, legal bundles, arm64 slices,
deployment targets, LaunchAgent payloads, and package layout. These are source
and candidate-artifact gates; they do not prove installation, LaunchAgent
lifecycle, upgrade/uninstall data preservation, or fresh-host acceptance.

### Debian

[`build-deb.sh`](../../../hub/scripts/build-deb.sh) builds architecture-bound
amd64 or arm64 packages and can include reviewed Fleet sidecars when both
sidecar binaries and evidence are supplied. The documented default is a
core/Legacy package; core-only packages deliberately exclude Fleet companions.
Systemd units and package scripts provide hardened service paths and data
permissions. A `.deb` candidate still needs fresh installation,
startup/readiness, restart/persistence, cleanup, and applicable
upgrade/uninstall evidence.

Some operator pages still contain historical 2026.36.1 install commands. They
must be reconciled to the current 2026.36.2 source-only candidate before being
treated as current installation instructions.

### Docker

The current [`Dockerfile`](../../../hub/Dockerfile) is a locked-source,
multi-stage core Hub image with a non-root runtime user.
[`compose.yaml`](../../../hub/compose.yaml) uses a read-only root filesystem,
dropped capabilities, `no-new-privileges`, temporary storage, a named data
volume, read-only configuration/TLS mounts, and loopback-only host publication
of port 8443. The checked-in static test validates file presence, Compose
shape, security markers, and documented bootstrap commands.

This is a core Hub Docker candidate. The full Fleet/Viewer/Home Assistant/Edge
stack is not present in the current Compose product. Docker daemon/runtime,
architecture, persistence, upgrade, recovery, browser reachability, and
companion integration remain unverified. Static Compose checks must not be
reported as Docker support. The current operator guide is
[`install-docker.md`](../../../hub/docs/guides/install-docker.md).

### Companion source bootstrap

Companions are intentionally outside the Hub payload and are installed through
the typed, source-bound companion command. The current fixed registry contains
Hub-owned TypeScript Node and browser rows. Protocol is source-registered
pending independent final binding; Swift, Home Assistant, Viewer, and Edge
remain fail-closed or incomplete at the Hub registry seam. A local companion
source candidate is not a published cohort and cannot change installed matrix
counts.

## Evidence and acceptance boundary

The current source records development evidence from Hub Rust tests,
formatting, clippy, installed-host and interop suites, focused Fleet listener
and matrix suites, companion bootstrap tests, repository-layout and provenance
checks, and Docker static packaging checks. Those results were not rerun for
this assessment and remain source/candidate evidence with their original
identities.

The current acceptance boundary is:

- no required macOS, Debian amd64, or Debian arm64 installed cell has passed;
- no complete matrix receipt exists;
- no Docker runtime acceptance exists, with the documented daemon-unavailable
  boundary retained;
- no production broker, vehicle command, service restart, or live Fleet/Edge
  acceptance was performed as part of this snapshot;
- the quarantined ARM guest and production services remain untouched;
- no commit, push, release, tag, binary/image upload, or public publication
  was performed.

History-only TeslaMate evidence and passive live-collection evidence remain
separate from installed and consumer acceptance. A build, package inspection,
green source suite, synthetic fixture, or readiness endpoint cannot substitute
for durable observation, lifecycle, cleanup, and descendant-process proof.

## Ordered work toward the requested product floor

The root plan deliberately puts the ordinary user journey before polished
distribution and the formal matrix. The recommended Hub sequence is:

1. **B1 / Milestone 1a — simple Debian 13 ARM64 Hub plus Viewer bootstrap.**
   Use the primary development VM, actual Hub binary and SQLite store,
   documented service/configuration paths, real HTTPS origin and browser
   trust, the public TypeScript package, and the existing Viewer route. Pair
   normally, show seeded development vehicle/current/history data, restart both
   services, prove data/identity persistence, rerun safely, and remove Viewer
   without breaking Hub. Seeded data must remain labelled; it is not passive
   collection or TeslaMate parity.
2. **B2 / Milestone 1 — selected helpers in their real roles.** Add Protocol
   and the Node/browser consumers against the current Hub profile; load Home
   Assistant into an explicitly selected supported HA runtime; and exercise
   Edge's receiver, encrypted spool, durable commit/ACK, retry, duplicate, and
   restart paths. Keep deselected companions unnecessary for Hub-only
   operation. Do not invent a native Home Assistant daemon.
3. **R1 — collection, migration, recovery, and sustained operation.** Name the
   TeslaMate version and observation source, map fields/units/null semantics
   and boundaries, and prove passive observations, reconnect, duplicate and
   out-of-order handling, token expiry, outages, crash recovery, migration,
   backup/restore, and retention. Keep synthetic fault tests separate from
   authorized passive observation; do not wake a vehicle or cut over a live
   collector.
4. **D1 — polished delivery.** Add deterministic interactive/unattended
   component selection, a Debian core/optional/bundle route, visible
   deselectable macOS 13 package choices with correct LaunchAgent ownership,
   and explicit Docker core/optional/full profiles. Exercise missing
   prerequisites, failed and repeated selection, reboot, outage, restart,
   upgrade, rollback/recovery, and data-preserving uninstall. The component
   inventory must record selected and unselected components and fail before
   mutation on a missing runtime or digest.
5. **X1 — cross-platform and final clean-host acceptance.** Complete local
   macOS and authorized VPS work, then use fresh owner-provided Debian 13
   amd64 and arm64 targets for exact candidate identities. Only here run the
   formal full matrix and require `21/21` installed cells, `444/444` case
   slots, and `10/10` cohorts, including runner-owned stop and descendant
   cleanup proof. Final Docker architecture/runtime and applicable upgrade,
   recovery, and uninstall evidence belongs here as well.

The formal full matrix is a final acceptance gate. Its pending counters must
not delay B1 or B2, and B1/B2 results must not be described as a matrix pass.
After X1, reconcile documentation and any source-only catalog update under
the existing explicit source-write authority. No release, tag, registry
upload, image upload, or binary publication follows automatically.

## Historical classification

The root `MASTER_PLAN.md` and `PRODUCT_SPEC.md` are the current planning
authority, and Hub `docs/development/PLAN.md` is the current Hub product plan.
The compatibility ledger is the current state record. The 2026-09-05
ecosystem compatibility specification/plan, 2026-09-08 superpowers plans,
archived assessments, and retained receipts are historical or source-evidence
inputs unless their claims are freshly verified against the current authority,
source, and candidate.

The 2026-09-08 Docker plan is useful scope/evidence for the core candidate and
future companion profiles, but checked-in core Docker files are the only current
implementation. The 2026-09-04 macOS redesign material and 2026.36.1
release/package documentation are historical design or release evidence, not
proof for the current 2026.36.2 candidate. Prior zero-entry snapshots predate
the current TypeScript source binding and must not overwrite the current
ledger; neither snapshot is an installed pass.

## Files reviewed

- [`MASTER_PLAN.md`](../MASTER_PLAN.md), [`PRODUCT_SPEC.md`](../PRODUCT_SPEC.md),
  root and Hub `AGENTS.md`
- Hub [`PLAN.md`](../../../hub/docs/development/PLAN.md),
  [`Cargo.toml`](../../../hub/Cargo.toml), `src/application/main/cli.rs`,
  `src/api/`, `src/auth/`, `src/collection/`, `src/import/teslamate/`,
  `src/storage/`, and `src/sync/`
- [`build-macos-app.sh`](../../../hub/scripts/build-macos-app.sh),
  [`build-macos-service-package.sh`](../../../hub/scripts/build-macos-service-package.sh),
  [`build-deb.sh`](../../../hub/scripts/build-deb.sh), and
  `scripts/test-docker-packaging.sh`
- [`Dockerfile`](../../../hub/Dockerfile), [`compose.yaml`](../../../hub/compose.yaml),
  `packaging/docker/`, and [`install-docker.md`](../../../hub/docs/guides/install-docker.md)
- Hub `docs/guides/`, `docs/compatibility/{matrix.json,execution-state.json}`,
  source-evidence plans, and `provenance-manifest.json`
