# Code review — Hub, dependencies and App v7 bridge

> **Historical review of 25 September 2026.** It is not a list of open defects. Some were repaired since. For example, `require_local_loopback_access` in `src/api/server.rs` now guards the local API. Its line numbers and older package names no longer match. See the [handover](../../../.plan/STATE.md) and the [plan](../../../.plan/master-plan.md) for the work today.

Date 2026-09-25. Static, read-only review of clean `main` checkouts (Hub `492cff9`,
Protocol `e33a296`, Edge `e08dffd`, Swift SDK `790ad4f`, TS SDK `beb79c9`, HA `170fab1`)
and the uncommitted App v7 bridge diff on `app/` `main` (`a467ff23`). Six independent
reviewers covered separate areas; the coordinator re-checked the top findings in code
(marked ✔). Nothing was built or run. Severity: **P1** data loss, security or a v7
blocker; **P2** wrong behaviour in plausible cases; **P3** cleanup.

## Overall

The code is careful: IMMEDIATE transactions, checked integer conversions, NOFOLLOW
credential reads, constant-time token checks, strict digest parsing and a correctly
idempotent Edge spool. The problems cluster in four places: the Hub's sync contract
(what it serves and how it is specified), credential lifecycle across every client,
collector robustness on a sleeping or degraded Mac, and the unfinished App bridge.

## What blocks App v7

1. ✔ **Hub serves the wrong snapshot.** `hub/src/storage/db/import_finalization.rs:1194`
   picks the newest full snapshot regardless of schema. After a TeslaMate import that is
   the updates-only 2.2 pack (settings, car, `updates`; no drives/positions/charges —
   `src/sync/updates_delivery.rs:1092`). 2.2 clients get no history; 2.1 or header-less
   clients get 406. This is why Grok's bridge had to fall back to the full 2.1 lineage.
   Fix: select the newest snapshot whose schema the client supports; add a mixed-catalogue test.
2. **App commits the 2.1 lineage before checking 2.2** (`app/Teslatlas/Networking/TeslatlasHubImportService.swift:52`).
   Any later 2.2 failure leaves a changed mirror that is never re-bound.
3. **App reports a 2.2-only import (0 drives) as success** (`TeslatlasHubImportService.swift:52-83`),
   contrary to PLAN V7-012; the test at `TeslatlasHubClientTests.swift:668` asserts it.
4. **The sync contract is not machine-readable.** `teslatlas-protocol/profiles/hub-http-v1/1.0.0/sync-regression.json`
   is five prose sentences: no schemas for the 2.1/2.2 manifests, no-op or pack object,
   no status tables, no limits. The prose ("missing negotiation returns 406") disagrees
   with the Hub (200 for header-less 2.0/2.1, 400 for malformed headers). No SDK
   implements sync, so App v7 is the only consumer and has no shared tests.
5. **The 365-day pack decision** (option a/b/c) — see "Notes for the pack decision".

## Hub — P1

- ✔ **Live efficiency stored 1000× too small.** `src/storage/db/projection_helpers.rs:293`
  writes kWh/km into `efficiency_wh_per_km`; import converts to Wh/km
  (`src/import/teslamate/projection.rs:1554`). The first live charge commit syncs
  0.152 instead of 152 to the App. `tests/schema22_and_lifecycle.rs:1784` locks the bug in.
- ✔ **Unauthenticated loopback API with no Host check.** `src/api/server.rs:1690` returns
  a nil device when device auth is off (the macOS default: plaintext `127.0.0.1:8080`).
  No Host validation, so a DNS-rebinding page or any local process can read vehicles,
  live location, drives and packs. Fix: enforce Host = bind/localhost; better, a 0600 local token.
- **Legacy streaming stalls during discovery backoff.** `src/collection/collector/owner_supervision.rs:243`
  sleeps 30–900 s inline in the only loop that drains stream events; the 256-slot channel
  fills, Tesla drops the stream, drives get gaps.

## Hub — P2

Sync / API / auth
- `/sync/noop` returns a signed 503 for permanent states (`server.rs:1616`); clients retry forever.
- Every delta-v2 manifest request re-hashes all packs synchronously on async workers
  (`server.rs:1454` → `lineage_verification.rs:1174`); blocking SQLite throughout handlers.
- Manifest signing key comes only from unauthenticated discovery (`server.rs:1076`);
  pin it in the invitation/claim and add a key id.
- Token rotate is not retry-safe and bearers hard-expire at 30 days
  (`storage/db/identity_and_audit.rs:218`, `db.rs:62`). Edge already uses a 24 h overlap.
- Invalid `device_name` on claim → 503 instead of 400/422 (`server.rs:1403`).
- Public TLS listener: no connection cap, header-read or idle timeout (`server.rs:856`).
- `tlsPin` hashes the leaf certificate, so renewal breaks every paired device (`application/main/pairing.rs:97`).

Storage / import
- Every `HubStore::open()` writes (`PRAGMA application_id`, `catalogue_helpers.rs:582`),
  taking the write lock and fsyncing a WAL frame.
- Every import deletes and reinserts the whole per-row state table (~11M rows) in one
  write transaction (`import_state.rs:671`); other opens time out after 5 s.
- First V2 base marks pending live changes as published (`transaction_helpers.rs:117`);
  pre-import live rows never reach the App.
- Fixed caps (32,768 drives, 65,536 states) reject long histories (`import/teslamate/direct.rs:635`).
- Open-session read scans every drive-less position in history, capped at 100k, with a
  quadratic merge (`import/teslamate/reader/credentials.rs:358`, `importer.rs:144`).

Collection / runtime / service
- Edge ingestion is head-of-line blocked: one unreadable record wedges the lineage with
  no quarantine (`collection/edge_delivery.rs:276`).
- `interval_seconds = 0` + Fleet Telemetry passes validation but never runs renewal
  (`application/main/migration.rs:46`); the migration pause marker writes exactly 0.
- Fleet renewal uses a monotonic clock that stops while the Mac sleeps (`collector/fleet_supervision.rs:407`).
- CLI `install` omits `tesla-http-proxy` (`application/main/macos_service.rs:561`);
  plist has no stdout/stderr paths, so launchd discards every error.
- `install` cannot upgrade a running service (`application/main/dispatch.rs:204`).
- `doctor` always fails while Serve runs: WAL never truncated (`projection_helpers.rs:807`).
- Store errors in the Edge consumer exit Serve (`collection/edge_delivery.rs:381`).

macOS control app and tooling
- Window hidden until two status commands finish (up to ~60 s) since 478a913 (`macos/.../AppDelegate.swift:249`).
- Tesla login window closes on benign WebKit -999/102 (`TeslaAuthWindowController.swift:336`).
- Development runtime Start doesn't reload a changed mode (`DevelopmentHubRuntime.swift:538`).
- `scripts/build-macos-app.sh` packages `$ROOT/target/release`, which clean-development
  no longer writes; its toolchain lock also requires the absent Xcode-beta.
- `scripts/test-macos-appkit*.sh` default `DEVELOPER_DIR` to the absent Xcode-beta.
- `hub/target` (605 MB) is rust-analyzer output (Homebrew Rust 1.98.1, `~/.cargo`);
  set `rust-analyzer.cargo.targetDir`. Other scripts also write under `hub/target`.
- ~250 lines of dead dashboard views still updated every 15 s and asserted by tests
  (`MainWindowController.swift:323-555`).

- ✔ `hub/scripts/verify-repository-layout.py` already fails on `main` (~670 errors:
  uppercase doc names, root `DESIGN.md`/`PRODUCT.md`, a 3,113-line test file and broken
  links under `docs/workspace-planning/`). Either fix the tree or scope the gate.

## Hub — P3 (selected)

Nil vehicle UUID → 503 on `/current` and sync routes; inconsistent 400/406 for malformed
schema headers; unreachable 406 branches; no `Cache-Control: no-store` on claim/rotate/
vehicles; retired vehicles' packs still served; loopback shares one 2-download slot pair;
fleet-telemetry route mounted on the public router; dead `api/transport.rs` (957 lines)
and test-only fixture code in release builds; four duplicated pack writers with a wrong
`TooManyRows` error; stale "2.2 cannot reach the catalogue" comments; geofences never
deleted; duplicated open-session seeding; the staged import pipeline has no production
caller (~2k+ lines); stale `allow(dead_code)` on live 2.2 reader code; latent `expect`
in `PackSink::into_parts`; `suspend_min` overflow panic; duplicated `accept_discovery`;
unused `tokio-util`; lease vs launchd `ExitTimeOut`; `service start` always `kickstart -k`;
pairing expiry unbounded; unsafe-dir error names no path; UI decisions by comparing
display strings; SIGPIPE can kill the control app; three different timeout tables.

## Dependencies

Protocol
- P1: sync contract missing as artifacts (see v7 blocker 4).
- P2: all five `compatibility/hub.json` certify Hub `git:7fe8cb2…` as `2026.36.2`; HEAD is
  44 commits later, changes wire behaviour and still says `2026.36.2`.
- P3: rich 1.0–1.2 profiles reuse Hub paths with shapes no Hub serves.

Swift SDK
- P2: `TeslatlasCurrentHub` has no sync API and doesn't validate `manifestPublicKey`.
- P2: exact Hub version allowlist `["2026.36.2"]` (`CurrentHubBinding.swift:85`) — any Hub patch breaks shipped clients.
- P2: `rotateCredential` races concurrent reads; expired bearer cannot rotate.
- P3: dead `RangeResumeValidator`/`AtomicJSONStateStore`; leaked URLSession per claim; 503 mapping inconsistency.

TypeScript SDK
- P2: `rotateDevice` races in-flight requests (`src/hub/client.ts:248`).
- P3: UUID regex stricter than the profile; no default request timeout.

Edge
- P2: ack validated against a batch rebuilt at ack time (`src/spool.rs:699`); a new
  admission during commit makes every ack 400 and throttles delivery.
- P2: `batch_max_records` may be 1024 but acks list at most 256 → infinite redelivery.
- P2: all spool I/O is synchronous under a std Mutex in axum handlers.
- P2: orphan temp files block delivery only until the next restart; readiness never recovers.

Home Assistant
- P1: never rotates; every install drops to reauth 30 days after pairing (`current_hub_client.py:408`).
- P2: plaintext allowed for any host; pin cannot replace CA validation.
- P3: pin mismatch looks like an outage; one skewed vehicle fails the whole snapshot; dead code; removed vehicles never cleaned up.

## App v7 bridge — before committing

1. Stage by hunk: `project.pbxproj` sets `CURRENT_PROJECT_VERSION` back to 30 and mixes a
   deployment-target change; `build-xcframework.payload.bash` mixes the Rust 1.98.1 bump.
2. Fix blockers 2 and 3 above.
3. Tests: gate lab tests behind an opt-in variable; don't open `journey-live.sqlite` in
   place (it migrates the lab mirror); clean temp dirs; add a synthetic signed fixture
   (test key, fake VIN, no locations) with self-contained `importLatest` tests.
4. Accept exactly the TeslaMate revisions Hub accepts (`d6c43bc8` and `e8d24886` with `ea850d1b`).
5. `activated` is always true, so every refresh re-binds and clears caches; merge both reports.
6. The 2.2 branch sits inside the manifest stage's `catch`, so failures are logged against the wrong stage.
7. Packs are buffered in memory then written again; lineage downloads went serial
   without 503/Retry-After handling; dead `URLSessionDownloadTask` branch.

Dirty-path grouping (by content): **bridge** — the five `TeslatlasHub*.swift`, the two
new Schema22 files, `hub_import_v22.rs` pin, the two Hub test files, the slice scripts,
`GOAL.md`, `docs/development/README.md`; **toolchain/RustSec refresh** —
`rust-toolchain.toml`, provenance, dependency/freshness scripts, `Cargo.toml/lock`,
`deny.toml`, third-party notices/SBOM, `vendor/rustsec-advisory-db`; **17 Sep Grok
Xcode 27 upgrade** (file times and Grok session `01a0ae02`, per App Dev; see
`app/docs/development/v7/CODE_REVIEW.md` R8) — `shared_read_helpers.rs`,
`export_snapshot.rs`, `local_mirror_bridge.rs`, two Swift views, eleven unrelated test
files; **other 6.0.1 work** — `legacy_owner.rs` (23 Sep, Codex; superseded by `a9b0ea26`, drop once the owner confirms). Don't commit `.serena/`.

## Cross-repo themes

- **Credential lifecycle:** Hub rotate has no grace; SDKs race; HA never rotates; Edge's
  24 h overlap is the model to copy.
- **Trust:** no client pins the manifest key; `tlsPin` is a leaf hash; HA allows plaintext.
- **Versioning:** Swift pins an exact Hub version while the Hub's version string no
  longer identifies its wire behaviour.
- **Negotiation:** protocol prose, Hub status codes and App expectations disagree on 400/406/503.

## Notes for the 365-day pack decision

- Limits are compile-time (`hub/src/api/protocol.rs:523`: 512 chunks, 1M rows, 64 MiB,
  256 MiB) with no negotiation; raising them (b) needs a coordinated App release, and
  old Apps reject larger packs. The row cap counts all tables and is hit first.
- 2.2 is single-pack by construction: ordinal 0 only (`validation.rs:206`), the no-op
  and source proof carry one `pack_sha256` (`updates_delivery.rs:119,167,2202`).
  Multi-chunk (a) needs a wire change there, but `signed_full_snapshot_manifest` already
  accepts several chunks and the 2.0/2.1 importer already writes 50,000-row chunks.
- The 2.2 writer holds the whole snapshot in RAM (`model.rs:1099`); (b) would hold 6.3M
  positions in memory, (a) avoids it. Temp disk reservation scales with the limits.
- No position thinning exists, and the 2.2 source proof requires exact TeslaMate rows,
  so (c) needs a separately derived table.
- Today's 2.2 carries no positions at all; blocker 1 must be fixed first either way.
- Recommendation: (a) multi-chunk 2.2, specified first in the Protocol repo.

## Tidy-up done or proposed

Done 2026-09-25: clean-development adopted; dead `WORKSPACE_AUTHORITY.md` links removed
from product `AGENTS.md`; superseded Mac directives moved to
`archive/2026-09-21-mac-completion-directives/`; `ENVIRONMENT.md` refreshed.

Proposed: rename the nine `AGENTS.md` snapshots under `hub/docs/workspace-planning/`;
move `hub/docs/development/evidence/` (26 MB of receipts for removed runtimes) out of
the product repo; retire `scripts/dev/launch-accepted-macos-hub.zsh`, `vm.sh`,
`debian13-arm64.yaml`, `storage.sh`; fix `hub/DESIGN.md` and `design-qa.md` dead
lab paths; delete regenerable `hub/target` and point rust-analyzer elsewhere.
