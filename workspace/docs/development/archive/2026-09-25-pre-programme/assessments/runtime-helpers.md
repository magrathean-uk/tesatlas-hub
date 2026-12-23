# Runtime helpers assessment

Inspection date: 2026-09-08. This is a planning assessment only. No source,
build output, service, container, package database, Git ref, or remote was
changed.

The scope is the optional Viewer, Home Assistant, and Edge roots. The active
Hub and App roots remain authoritative for shared compatibility and product
decisions. The three helper checkouts are independent `main` repositories and
must keep their unrelated dirty files.

## Working-tree snapshot

| Root | HEAD | Dirty paths | Current source boundary |
| --- | --- | ---: | --- |
| `teslatlas-viewer/` | `ba5424dcfeab59ac9fea0106f84fb5281672751a` | 25 | React/Vite browser client, packed static Node CLI, one-service Docker candidate |
| `teslatlas-home-assistant/` | `f650331a1af0cf33cec271bc7eefc0f1201ebd4e` | 40 | Custom integration, public HTTP client, HA Container example |
| `teslatlas-edge/` | `67650cd989f25835bd185d0d8c0ff4e3c8ff1bb2` | 51 | Rust ingress, pinned Fleet receiver bridge, native units, two-service Docker candidate |

The dirty-path counts are from the current porcelain inventory (modified,
deleted, and untracked paths included). The current worktrees contain active
implementation and planning edits; historical receipts and archived task
summaries are evidence only. The archived Viewer task
`01a07f89-5148-7463-b374-7b00232e082c`, Home Assistant task
`01a07f89-54c0-75c0-bcd2-5efc87b408bf`, and Edge task
`01a07f89-57a9-7831-9162-c1dede446ee9` were read. Their latest results agree
with the source docs below: local/source work is ahead of installed acceptance,
and pauses preserved the dirty trees.

## Current behavior and fit

### Viewer

Viewer is a deliberately small public-protocol browser client. Fixture mode is
fully local; live mode uses the public `@teslatlas/sdk/browser` export, keeps
pairing material in memory, and supports public discovery, pairing, current
vehicle state, and bounded drive paging. It visibly distinguishes absent,
stale, inferred, degraded, offline, and error data. It has no vehicle commands,
private collector access, persisted credentials, or analytics.

The source package requires Node 26.x, npm 11.x, and `tar`; the production
container is Node 26.8.1 on Debian slim and runs the static CLI as the non-root
`node` user. `Dockerfile` and `compose.yaml` provide one stateless Viewer
service on port 4173. The CLI has useful containment, method, fallback,
shutdown, and asset checks, but there is no systemd unit, LaunchAgent, Debian
package, macOS package, or service bootstrap for it. That is a reasonable
runtime shape if Viewer remains an optional browser endpoint selected by the
Hub bootstrap, rather than a required Hub daemon.

The current Viewer compatibility metadata is `candidate` with
`hub-http-v1@1.0.0` and empty tested-Hub and receipt arrays. Current docs record
local source, package, fixture, and managed-synthetic preparation; the
installed Hub browser route still requires a Hub-owned fixed registry entry,
trusted HTTPS/CORS origins, an external installed server, a disposable
invitation, controlled outage/revocation, and fresh re-pairing. Docker parsing
was recorded as passing, but image build, non-root runtime, HTTP probes,
restart, and clean stop have not been accepted in the current execution.

### Home Assistant

Home Assistant is a public-protocol custom integration. It manually probes a
Hub, checks stable identity before pairing, claims a short-lived invitation,
stores only the resulting device credential in the HA config entry, polls the
current profile once every 30 seconds with at most four current reads in
flight, and uses bounded backoff. It exposes read-only vehicle/current-state
sensors and redacted diagnostics. It does not use Hub storage, Tesla
credentials, private collector routes, SSE, commands, or unapproved entities.

The checked profile is `hub-http-v1@1.0.0`, requiring `query.vehicles` and
`query.current`; drive queries are optional and currently not used by the
integration. The development lock targets Python 3.14.2+ and Home Assistant
2026.8.3. `hacs.json` still declares Home Assistant 2026.8.0 as its minimum,
so the eventual support claim must be aligned to observed runtime evidence.

The installable shape is currently a copied
`custom_components/teslatlas_hub` directory, or a read-only mount in the
official Home Assistant Container. `compose.yaml` persists HA configuration,
mounts only the component read-only, and uses host networking. It is not a
Supervisor add-on, Debian service, macOS service, or standalone daemon. A Hub
companion bootstrap can select HA and link the component into an explicitly
provided `--ha-config`, but it does not start HA or reload its configuration.

The source handoff, profile binding, product tests, adapter tests, and static
Compose checks are recorded as complete in the current HA plan. The
compatibility entry remains `candidate`; no fixed installed runtime, real UI
pairing, normal 30-second scheduler receipt, reauthentication/reconfigure
continuity, replacement/reload/unload evidence, or Linux container runtime
receipt has been accepted.

The official HA deployment choices are Home Assistant OS and Home Assistant
Container. A future macOS package may offer to place the integration into an
explicitly selected existing HA configuration or prepare an explicitly
selected HA Container runtime, but it must not present Home Assistant as a
native macOS service or claim that staging files proves HA runtime acceptance.

### Edge

Edge is an optional user-operated Fleet Telemetry ingress, not a relay or
consumer API. A pinned Fleet Telemetry v0.9.4 receiver sidecar terminates
vehicle mTLS and posts strict decoded envelopes over loopback. Rust Edge writes
an encrypted, bounded spool, exposes a separate Hub mTLS plus rotating-bearer
pull/ack API, and leaves deduplication and durable commit ordering to Hub. It
has no Tesla account credentials, refresh tokens, command capability, or
vehicle-command route.

The source build requires Rust 1.98 and exact Go 1.27.0. Native docs cover
Debian/Ubuntu amd64 and arm64 and macOS 13+ Apple silicon. Linux systemd units
run Edge and the receiver under `teslatlas-edge` with file and capability
separation. macOS LaunchAgents run both processes as the signed-in user and
are explicitly development-only because they do not provide the Linux file
isolation boundary. There is no `.deb` output, package metadata, or macOS
`.pkg` product; native install is a source-build plus copied units/plists.

The Docker source shape is one image with an `edge` service and a `receiver`
service. It separates state, receiver bearer, Hub TLS, vehicle TLS, and config
mounts, runs UID/GID 10001, publishes Hub TLS on 8443 and receiver raw TCP on
8444/host 443, and keeps admission/health on loopback. Compose parsing and
source-level packaging exist. The Dockerfile’s bridge-build stage currently
invokes `build-fleet-telemetry-bridge.sh --target linux-amd64` unconditionally,
which is a concrete ARM64 composition gap: the Rust stage may be native ARM64
while the copied receiver remains amd64. A target-aware bridge build and
native amd64/arm64 image receipts are required before claiming a whole Docker
composition.

Edge compatibility metadata is `candidate`, profile
`edge-delivery-v2@2.0.0`, required Hub capability `edge.delivery.v2`, wire
versions 1 and 2 with no automatic v1 downgrade, and spool format 3. The
archived task records 73 Rust tests, a pinned receiver-to-live-Edge synthetic
admission/retransmission check, and current Hub local normal/fault lanes. Those
are source/process evidence only. Installed service-manager, receiver-wire,
Docker runtime, target matrix, and passive vehicle-wire evidence remain open;
the ARM64 target is specifically quarantined after protected-config access
failed.

## Current-Hub compatibility gaps

The current Hub source and ledger establish the following gaps shared by all
three helpers:

1. The canonical current profile is `hub-http-v1@1.0.0` with SHA-256
   `b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926`, but
   the fixed installed registry has no accepted Viewer, Home Assistant, or
   Edge row. Source manifests and local tests do not promote a companion.
2. Hub’s Docker guide currently describes a core-only Compose candidate and
   explicitly leaves optional Viewer, Home Assistant, and Edge services to
   their own reviewed cohorts. The public companion catalog is empty for the
   unpublished `2026.36.2` candidate, so production bootstrap must fail closed
   until an immutable cohort is admitted.
3. Viewer needs a runner-owned installed HTTPS origin, exact Hub CORS allow-list
   binding, normal browser CA validation, and a browser executable identity.
   Hub’s CORS code and source wire are preparation; they are not a current
   installed browser receipt.
4. Home Assistant’s required capabilities are present in the public profile,
   but current-Hub acceptance still needs the real HA runtime, UI pairing,
   scheduled polling, auth loss and reauth, endpoint reconfiguration, reload,
   unload, and replacement continuity. A green local suite does not prove
   those lifecycle boundaries.
5. Edge requires a Hub `collector.edge`/`edge.delivery.v2` consumer with mTLS,
   bearer, durable deduplication, gap handling, and ACK ordering. Hub’s generic
   source seed is not the accepted Edge fixture; the root-owned Edge fixture,
   installed observers, and target rows are still missing. Direct JSON
   admission is not receiver-wire proof.
6. Hub’s existing companion bootstrap is a source cohort selector and builder,
   not a service installer. It validates immutable profile/toolchain/source
   identities, can select `viewer`, `home-assistant`, and Linux `edge`, and
   records outputs under a prefix. It does not install Edge systemd units,
   create a Debian package, install macOS service payloads, start/reload HA,
   provision Viewer TLS/CORS, or bring up a complete Docker composition.

The existing execution-state ruling also says there are no separate companion
macOS installers or embedded companion payloads; one Hub CLI/source bootstrap
may resolve a verified cohort. The new desired “selectable macOS pkg services”
would change that boundary and needs an explicit authority/plan decision before
implementation. It must not be silently folded into the current bootstrap.

## Packaging and bootstrap target

The helpers should remain independently useful while sharing one immutable
cohort and one evidence model:

| Target | Suitable role | Current gap | Acceptance dependency |
| --- | --- | --- | --- |
| Hub companion bootstrap | Select exact Viewer/HA/Edge source cohort and emit install plan | Catalog is empty for current candidate; no service activation or whole-composition orchestration | Hub registry admission, reachable immutable cohort, per-root manifests/toolchains |
| Debian `.deb` | Edge plus pinned receiver and systemd units; optionally a separate companion package family | Edge has no package recipe/control files; current docs are source-copy instructions | Debian 13 amd64/arm64 native package build, install/upgrade/rollback and service-manager receipts |
| macOS `.pkg` | Explicit selectable Edge core and Fleet receiver LaunchAgents, with clear development-only isolation; optionally stage HA integration/Container setup; Viewer may remain a static endpoint | Only hand-written plists and source-copy instructions exist; no package components, selection UI, or uninstall/upgrade contract | Apple-silicon package install, selected-service lifecycle, HA staging semantics, path/mode checks, rollback and cleanup receipts; conflict ruling must be resolved |
| Home Assistant | HA Container component mount or existing HA config link | No standalone service package; no runtime/reload acceptance | Supported Linux Docker host, real Hub, UI/scheduler/reauth/replacement evidence |
| Viewer | Packed npm CLI or stateless OCI service | No native service package; Docker runtime pending | Node/package identity, trusted browser origin, image/runtime and clean-stop receipts |
| Whole Docker composition | One operator composition with Hub plus selected companions and isolated mounts/networks | Hub Compose is core-only; helper Compose files are independent and not joined | Target-aware images, secret/mount ownership, startup ordering, health, persistence, replacement and architecture receipts |

## Proposed milestones and dependencies

These are planning milestones only; the next implementation turn must recheck
all three HEAD/status values and preserve the current dirty paths.

### R0 — Resolve product and packaging authority

Decide whether selectable macOS packages are allowed to supersede the current
“no companion package/embedded payload” ruling. Define whether Edge `.deb` is a
standalone optional package or a Hub-cohort output, and whether Viewer is ever a
managed service. Freeze product/profile identities separately from package
version `2026.36.2`. Dependency: owner decision and Hub plan update.

### R1 — Immutable companion cohort and bootstrap contract

Extend the Hub-owned companion catalog only after the three source trees,
profile bundles, lockfiles, toolchains, and produced artifacts have exact
digests. Keep bootstrap fail-closed, non-root, idempotent, and source-only.
Add explicit output records for selected service components, target OS/arch,
required credentials/certificates, and the fact that service start/reload is a
separate operation. Dependency: R0, current-Hub registry admission, and all
three source manifests.

### R2 — Edge native package family

Add reviewed Debian package metadata for Rust Edge, the pinned receiver,
format guard, configs, systemd units, owner/mode defaults, upgrade hooks, and
rollback semantics. Package amd64 and arm64 separately; never cross-install a
receiver binary. Keep receiver and Edge files isolated. Dependency: R1, exact
Go 1.27.0 or an admitted immutable bridge artifact, and fresh Debian target
resources.

### R3 — macOS selectable services

If R0 permits it, package Edge core and receiver as independently selectable
components with separate LaunchAgent lifecycle, fixed state paths, explicit
development-only isolation, and safe uninstall/upgrade behavior. Do not imply
Linux-grade process/file isolation. Viewer should be a separate static endpoint
choice, not silently a third daemon. Dependency: R0, signed/notarization policy
if required, and a real Apple-silicon package lifecycle receipt.

### R4 — HA and Viewer runtime admission

Run the existing public-profile adapters against an admitted current Hub. For
Viewer capture trusted TLS/CORS, pairing, 25/25/1 paging, outage recovery,
operator revoke, and fresh re-pair. For HA capture UI pairing, the real
30-second scheduler, current reads, auth expiry/reauth, endpoint replacement,
reload/unload, and persistent entity/config continuity. Keep each root’s
compatibility metadata candidate until Hub accepts redacted receipts.
Dependency: R1, Hub fixture/registry, one usable macOS arm64 target and Debian
13 amd64/arm64 targets.

### R5 — Edge installed and Docker acceptance

Execute normal/fault Edge lanes through the actual receiver-wire boundary and
Hub durable consumer. Prove package/service install, restart, replacement,
spool migration, ACK/replay, cert/bearer failure, bounded stop, and cleanup.
Repair the Docker bridge target selection, then build native amd64 and arm64
images and run the full two-service composition with mount isolation, health,
raw TCP receiver ingress, Hub drain, restart/replacement, rotation, and
persistence. Dependency: R2, R3 where applicable, Hub Edge fixture, and
daemon-equipped Debian targets.

### R6 — Unified composition and source-only publication

Define one documented operator composition that can select Hub, Viewer, HA,
Edge, and receiver roles without sharing private mounts or ambiguous ports.
Validate startup order, health/readiness, TLS/CORS, persistent state, update,
rollback, and clean shutdown. Publish only after every required installed row,
Docker architecture row, and review is accepted; keep GitHub storage-only and
exclude credentials, private receipts, binaries, releases, tags, and CI.
Dependency: R4 and R5 plus final owner review.

## Exact next files and ownership

| Work item | Files to inspect/change when authorized | Owner/dependency |
| --- | --- | --- |
| Bootstrap catalog/output contract | `hub/tools/companions/{catalog*.json,cli.py,recipes.py,core.py,targets.py}`, `hub/docs/guides/companion-setup.md`, `hub/docs/compatibility/{matrix.json,execution-state.json}` | Hub; R0/R1 |
| Viewer runtime packaging | `teslatlas-viewer/{Dockerfile,compose.yaml,package.json,bin/teslatlas-viewer.mjs,docs/verification.md,docs/superpowers/plans/2026-09-08-working-product-plan.md}` | Viewer; R4/R5, no native package unless R0 expands scope |
| HA runtime packaging | `teslatlas-home-assistant/{compose.yaml,docs/docker.md,README.md,custom_components/teslatlas_hub/**,tools/matrix_live.py}` | HA; R4 and supported Linux Docker resource |
| Edge Debian/native packaging | `teslatlas-edge/{packaging/linux/**,packaging/config.toml.example,packaging/fleet-telemetry.json.example,scripts/build-fleet-telemetry-bridge.sh,docs/operations/native-installation.md,docs/operations/upgrade-backup-recovery.md}` | Edge; R2 and exact target toolchains |
| Edge macOS package | `teslatlas-edge/packaging/macos/**`, new package recipe/docs only after R0 | Edge + Hub packaging owner; R3 |
| Edge Docker target fix | `teslatlas-edge/Dockerfile`, `compose.yaml`, `docs/operations/docker.md`, bridge build script/lock if needed | Edge; R5, must preserve bridge pin |
| Whole composition | `hub/{compose.yaml,Dockerfile,packaging/docker/**,docs/guides/install-docker.md}` plus companion integration manifests | Hub coordinated with all roots; R6 |

## Proof ledger

| Boundary | Existing evidence | Missing acceptance |
| --- | --- | --- |
| Viewer | Archived local source/package/fixture and coordinator preparation; static Compose parse | Current installed Hub browser session, trusted TLS/CORS, revocation/re-pair, Docker image/runtime |
| Home Assistant | Current plan records 115 passed/2 skipped, 49 changed-module tests, Ruff and static Compose checks | Fixed registry row, real HA UI/scheduler/reauth/replacement/unload, Linux container runtime |
| Edge | Current plan records 73 Rust tests, exact pinned bridge synthetic retransmission, Hub local normal/fault lanes, static Compose parse | Debian/macOS service installs, receiver-wire installed matrix, native amd64/arm64 Docker runtime, passive vehicle provenance |
| Hub bootstrap | Source-only companion recipes validate profiles, lockfiles, toolchains, and selected outputs | Non-empty admitted catalog, service/package orchestration, complete composition and target receipts |

No claim in this document promotes a helper to “installed,” “released,” or
“current-Hub compatible.”
