# Execution directive — current macOS functional integration

Revision: 2026-09-20. Follow [workspace authority](../../WORKSPACE_AUTHORITY.md)
and [MASTER_PLAN.md](MASTER_PLAN.md). Make the existing six-product solution useful
on this Mac. Packaging, public distribution and old platform floors are deferred.

## Start here

Reconcile the interrupted Protocol run, running Debian guest, lock and runtime
ownership before altering them. Re-measure disk space: the audit found about 28 GiB
free, below the 30 GiB floor. Reclaim only proven inactive reproducible output if
needed, preserving source, receipts, App/shared tooling and unique data. No new Mac
guest is needed.

Run current Hub natively with a fresh owned development config, TLS identity and
synthetic dataset. Reuse scripts/dev/run.sh and existing launch helpers; fix only
needed toolchain/path issues. Build directly from source, without invoking package
or release pipelines. Prove discovery, durable current/history reads and restart.
Record actual source plus relevant dirty-file identity and profile.

In parallel, Protocol/SDK workers prepare independent conformance and consumers;
Edge and HA prepare exact configs and focused cases. Use Sol for implementation
and integration; give each worker owned paths, a behavior and a stop condition.

## MAC-0 — owned development environment

Hub owns one runtime map: processes, state/config/log directories, endpoints,
source/profile identities, toolchains and start/stop commands. Existing commands
come first; add a thin developer launcher only if setup needs it. No new framework
or duplicate per-product VM. Reuse the owned ARM64 guest for the official HA runtime
only after checking its ownership and installed engine; this is a Mac-hosted
compatibility runtime, not Linux product certification.

Pass: an operator can launch native Hub, identify its data/logs, check status,
stop/restart it and diagnose bad config. Preserve data, scoped trust and private
networking. No weakened global security settings or public ingress.

## MAC-1 — native Hub behavior and control UI

Use the existing control app under hub/macos/ and CLI. Make setup, configuration,
service control, status, diagnostics and everyday use work against the source-run
backend. If UI launch is coupled to installer/release metadata, add an explicit
local development connection path without weakening production installation/trust
checks. Never use the separate app/.

Verify import/storage/migration, current/history, opaque cursors, ETag/304,
sync manifest/no-op, authorized pack streaming/export, pairing/replay,
rotation/revocation, TLS/CORS and stable errors. Do not advertise unsupported
/v1/events or /v1/data-quality routes. Exercise Legacy/Fleet adapter emulation for
credential/trust/retry/recovery behavior; real accounts need separate authority.

Verify repair/retention, persistence and recoverable failures with disposable data.
Data backup, config/TLS recovery and provider-credential recovery are separate
workflows. A data backup must not silently restore revoked pairing authority.

Pass: the native UI/CLI and supported APIs work through ordinary use, restart and
isolated backup/restore, with visible errors and no unexplained data loss. This is
functional recovery, not packaged upgrade/rollback certification.

## MAC-2 — optional native Edge and Fleet dependencies

Use pinned receiver/overlay and any command proxy needed by an existing Fleet
path, ARM64 build/run helpers and fresh credentials. Hub stays usable without
them. Keep mTLS strict, account credentials out of Edge and command-proxy tests
confined to local emulation.

Prove receiver → encrypted bounded spool → Hub durable projection → occurrence-bound
ACK, then lost ACK, deduplication/conflicting identity, gap/disposition,
quota/backpressure, disconnect/restart, credential rotation and status/doctor.
Verify spool recovery and data-preserving stop/start on this Mac. Historical locks
listing paused architectures do not authorize building them.

Pass: one readable projection per admitted event, no premature ACK/data loss,
bounded degraded behavior and actionable diagnostics. Historical G5 is a reference,
not current native-Mac acceptance. This lane needs the Hub delivery/storage subset,
not all MAC-1 functionality.

## MAC-3 — contracts and public native consumers

Protocol owns distinct rich profiles 1.0.0–1.2.0, hub-http-v1@1.0.0 and
edge-delivery-v2@2.0.0. Verify current-Hub/Edge bindings against the implementation.
Test rich operations with their deterministic conformance/reference harness;
never invent rich Hub routes to make checks pass. A remote-wire smoke is only
one assertion, not complete product acceptance.

TypeScript: use public root/Node/browser exports through external consumers.
Prove Node TLS/leaf-pin pairing, auth/errors, reads, cursors, ETags, rotation and
recovery. Real-browser Web PKI/CORS supports reads with provisioned credentials;
invitation pairing requires a caller pin-capable transport. Without it, fail
before network I/O. Provide a usable local pairing path; browser Fetch cannot
supply raw certificate pin validation. A minimal consumer harness is sufficient.

Swift: build all four public libraries and run external native Mac consumers.
TeslatlasHubSDK/TeslatlasCommands use rich Protocol; TeslatlasHubV1Compatibility
retains its separate deployed binding; TeslatlasCurrentHub exercises actual Hub.
Verify trust/auth/query/error/recovery at the correct boundary. Current Mac proof
does not certify macOS 14, iOS 17 or every compiler floor.

Pass: TS and Swift consume the same native Hub data and recover correctly; all
public surfaces pass checks against the appropriate contract, not imaginary routes.
Reference checks run independently of runtime readiness.

## MAC-4 — Home Assistant hosted on this Mac

Use the supported HA runtime in the existing owned ARM64 guest and current component.
Verify a private guest-to-host route, correct TLS hostname/SAN, scoped trust and
paired credentials. Guest localhost is not native Mac Hub. Do not create public
ingress or invent a native macOS HA service.

Perform the normal headed UI journey: configure/pair, scheduled non-overlapping
polling, dynamic vehicles/entities, units/zero/null/unknown/unavailable semantics,
outage recovery, same-entry reauth/reconfigure, reload/disable/re-enable, restart,
diagnostics redaction and unload/removal. Preserve required config/device/entity
identity and unrelated HA data; exercise applicable component migrations.
HACS submission and HA OS/platform matrices are deferred. The selected Container
inside Linux guest follows the [official Container route](https://www.home-assistant.io/installation/linux/#install-home-assistant-container);
[the macOS guide](https://www.home-assistant.io/installation/macos/) also uses virtualization.

Pass: HA works for an ordinary user against native Hub, not only through scripted
config-flow API calls. Needs Hub auth/read readiness, not all of F1/F3.

## MAC-5 — integrated normal use and operator handoff

State: **ACCEPTED_CURRENT_MAC_READ_ONLY_REAL_DATA_AND_RECOVERY.** The owner-only
acceptance receipt is retained outside the repository at
`/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-realdata-20260920/mac5-real-acceptance.private.json`
with SHA-256 `a98bebe3aa828ceed3bde30b381690133b6019f44552d75d7a71b3b150e699db`.

Run Hub alone, then the supported optional compositions with one source/profile
selection. Demonstrate import and synthetic/authorized ingress → durable Hub →
matching Node, real-browser, Swift and HA views. Edge ingests; it is not a consumer UI.
Check counts, ordering, units, null/zero/stale semantics and history bounds. Exercise
outage/restart, revoke/re-pair and restore into an isolated data directory.

The accepted path used a fresh owner-authorized read-only TeslaMate dump. Its source
was paused only for the dump, never written, and healthy within 15 seconds after
resume. The temporary database, role and tunnels were removed. This does not
authorize or prove live collection, public ingress, vehicle wake or commands.

Deliver one concise operator guide with actual build/start/setup/stop/restart
commands, state/log locations, trust/pairing, component opt-in, sample-vs-real labels,
backup/recovery and troubleshooting. Retain the usable owned setup with secrets
private; clean only disposable cohorts. The bounded real-data runtime and temporary
recovery secrets were removed; the retained synthetic loopback runtime remains.
Independent Sol/high final review returned `ACCEPT_NO_P1_P2_P3`.

## Evidence and deferred work

Use one source/runtime manifest and concise milestone results. Reuse evidence only
for unchanged assertions and matching source/target/profile. Check changed behavior;
avoid repeated green suites, archives and receipt-only microtasks.

Deferred: packages/installers/reproducibility, public catalog admission and package
predecessors/upgrade/rollback, Linux as a deliverable, macOS 13/14 and iOS 17 floors,
HA OS/HACS distribution, broader F5 live-data matrix and cross-platform F7.
The 36 F0 claims remain backlog, not commands to execute those lanes now.
App/Viewer and paused architectures remain excluded.
