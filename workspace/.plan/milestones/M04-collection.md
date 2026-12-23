---
id: M04
name: collection
weight: 15
status: planned
---
# M04 collection
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

Starts only after M02 is green. Beta collection path: Legacy on the Hub's own login only, inside G-approved windows; MyTeslaMate, Teslemetry, Tessie and new Fleet polling wait in BACKLOG.md.

## Goal
Inside a G-approved window on the owner's Mac, beside TeslaMate, the Hub collects the household car on its own login through restart, network loss and token expiry with durable storage, delivers each result once, keeps the car asleep, stops at the window's expiry, and meets the S2b idle, memory and intake targets.

## Definition of Done
- [x] Collector survives restart, network loss and token expiry with no lost committed observation (repo hub): `cargo test --locked --lib collector_resilience` (evidence: batch 4 on hub `main` 5e9eef4; M02-INT3 ran each suite once, umask 022: library 3359 passed and 0 failed, binary 129 plus the 1 test-side fix re-run, cli_admission 8, delivery_restart 8, AppKit 747 of 747; `.plan/work/M02-INT3/logs/`)
- [x] "Owner API refused" is a distinct state and never switches on polling or another source (repo hub): `cargo test --locked --lib owner_api_refused` (evidence: batch 4 on hub `main` 5e9eef4; M02-INT3 ran each suite once, umask 022: library 3359 passed and 0 failed, binary 129 plus the 1 test-side fix re-run, cli_admission 8, delivery_restart 8, AppKit 747 of 747; `.plan/work/M02-INT3/logs/`)
- [x] Interrupts before commit and after commit before acknowledgement give one logical result on retry (journey 2) (repo hub): `cargo test --locked --test delivery_restart` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] Mac status and Collection screen show the login, credential state and the open window with its expiry (repo hub): `scripts/test-macos-appkit-focused.sh CollectionStatusTests` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] Review: other-family review approves the collection changes (`.plan/work/REV-M04-T01/result.md`) (approved on the fourth round: `.plan/work/REV4-CX-M04-T05/findings.md` at 02ad141, merged as da80b1d)
- [ ] Review: journey 1 (Legacy on own login) inside a G-approved window on the owner's Mac: open and completed drives and charges, sleep behaviour, refresh and expiry failure, 429 handling, downtime gap, automatic stop at expiry (redacted attestation `.plan/work/M04-T04/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M04-T04/`)
- [ ] Review: S2b idle, memory and intake targets measured during that window are met or changed by a dated G decision

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M04-T01 | Harden the collector for restart, network loss, expiry and the refused state | codex | L | size:L, cross-cutting | done |
| M04-T02 | Add delivery and restart integration tests for journey 2 | codex | M | size:M | done |
| M04-T03 | Show login, credential state and window in the Mac app | codex | M | size:M | done |
| M04-T04 | Run live journey 1 and the S2b measurements in a G-approved window | terra | M | size:M, gate | todo |
| M04-T05 | Review the collection changes | sol | M | size:M | done |
| M04-T06 | Remove the pack file a failed collector publication leaves behind | sol | S | size:S | done |
| M04-T07 | Remove the delta and compaction packs a failed publication leaves behind | sol | S | size:S | done |
| M04-T08 | Close the M04-T05 review findings: window-fenced credential startup, one tick transaction, pack cleanup after install | sol | M | size:M, risk:high | done |
| M04-T09 | Fence every later credential-startup transaction, including failure records after sync waits and resumed rotation | codex | S | size:S, risk:high | done |
| M04-T10 | Check the startup fence again after BEGIN returns and correct the fence comment | sol | S | size:S, risk:high | done |
| M04-T11 | Expose the intake latency (admitted observation to durable commit) so it can be measured | terra | S | size:S | done (main 259bf7dd, pushed 17 Nov 18:00 GMT; DEC-208) |
| M04-T12 | The live connection to the car drops as a protocol violation and recovers slowly | codex | M | size:M, risk:high | done (main 8c8eafb3, pushed 17 Nov 18:54 GMT; DEC-214); the live proof is the next drive |

## Acceptance criteria
### M04-T01 Harden the collector for restart, network loss, expiry and the refused state
- One transaction per tick; no durable write for an empty poll; expiry routes to the M02 re-login state; "Owner API refused" is its own state; no path starts collection outside an open window; tests `collector_resilience` and `owner_api_refused` pass.
- repo: hub
- verify: `cargo test --locked --lib collector_resilience && cargo test --locked --lib owner_api_refused`
- files: `src/collection/**` except `src/collection/collector/authentication.rs`, `src/collection/window.rs`, `src/collection/window/**`

### M04-T02 Add delivery and restart integration tests for journey 2
- Integration test covers interrupt before commit, after commit before acknowledgement, collector and Hub restart, storage limit reached with an honest failure.
- repo: hub
- verify: `cargo test --locked --test delivery_restart`
- files: `tests/delivery_restart.rs`, `fixtures/delivery_restart/**`

### M04-T03 Show login, credential state and window in the Mac app
- Status shows the Hub's own login, credential state (including re-login needed and refused) and the open window with its expiry, as `docs/guides/collection-paths.md` describes after M02-T05; AppKit test `CollectionStatusTests` runs with no window activation, on the built-in screen only.
- Serial with M06-T04 (same module).
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh CollectionStatusTests`
- files: `macos/**`

### M04-T04 Run live journey 1 and the S2b measurements in a G-approved window
- G gate: G approves the window in advance; runs on the build M04-T05 approved; the Hub on its own login, TeslaMate running and untouched; one Hub collector at a time; no vehicle commands; rollback per `docs/operations/collection-windows.md`.
- Receipt: hub sha, window grant and automatic stop, persisted observations, one real drive and one charge, sleep behaviour, 429 handling, downtime gap; idle CPU, steady and peak memory (phys_footprint), intake p95; Hub credential audit showing only its own grant.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M04-T04/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M04-T04/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M04-T04 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M04-T04/**`, `~/dev/machine/records/teslatlas/hub-evidence/M04-T04/**`

### M04-T05 Review the collection changes
- Other-family review of T01 to T03 at a frozen hub commit; checks that no path enables polling after a Legacy failure or collects outside a window.
- repo: workspace
- verify: `test -s .plan/work/REV-M04-T01/result.md`
- files: `.plan/work/REV-M04-T01/**`

### M04-T06 Remove the pack file a failed collector publication leaves behind
- From BACKLOG (EXPL-M02-OWNER, 12 November 2026): a collector publication that fails after the pack write (`src/collection/collector/projection.rs`, near line 1046 on `main`) leaves a pack file under `packs/sha256` that no catalogue row retains; backups archive that directory whole, so orphans grow backups and return on restore.
- On that error the unretained pack is removed under the publication gate, never a pack a catalogue row or another publication still names (content-addressed files can be shared); a failed removal is logged and does not mask the original error. Confirm first with a failing test that the orphan exists today.
- Tests: a publication that fails after the pack write leaves no unretained file; a pack already retained by an earlier publication with the same digest survives the failure; the original error is still returned.
- Also state in the RESULT, from reading only, whether orphans left by earlier runs need a sweep at start-up and whether sync can ever serve an unretained file; build neither here.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib orphan_pack`
- files: `src/collection/collector/projection.rs`, `src/collection/collector/**`, `src/storage/**` (pack removal helper only)

### M04-T07 Remove the delta and compaction packs a failed publication leaves behind
- Follow-up named by M04-T06 (00ea78c, `hub/.plan/work/M04-T06/result.md` and `notes.md`): the v2 delta and compaction packs written from `src/collection/collector/owner_supervision.rs` have the same orphan shape as the full-snapshot pack M04-T06 fixed. Apply the same rule there: on a failure after the pack write, the unretained pack is removed under the publication gate (passing the gate down where needed), through `HubStore::remove_unretained_pack`; a retained or reused file, an ambiguous catalogue commit and a refused write guard keep the file; a failed removal is logged and the original error is returned.
- Confirm each orphan with a failing test first. Tests named with the prefix `orphan_pack_delta` and `orphan_pack_compaction`: no unretained file after the failure; a retained pack survives; the original error is returned.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib orphan_pack`
- files: `src/collection/collector/owner_supervision.rs`, `src/collection/collector/**`


### M04-T08 Close the M04-T05 review findings: window-fenced credential startup, one tick transaction, pack cleanup after install
- Repair round (DEC-131) for the three blocking findings of `.plan/work/REV-CX-M04-T05/findings.md` at f0d1703: (1) credential startup carries the run's window authority and rechecks it before each independent startup mutation, including after waits; (2) a supervised snapshot tick publishes with its already resolved identities, with no standalone identity or settings transaction after the tick commits; (3) a pack-writer failure after the final file is installed (final directory sync) removes the newly created, unretained object under the publication gate, keeps reused or retained objects and the original error, for the full-snapshot, delta and compaction publishers.
- Each finding gets a regression that fails before the change, as the findings file describes. No existing test weakened.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib collector -- --test-threads 3 && cargo test --locked --lib hub_pack -- --test-threads 3 && cargo test --locked --lib credential -- --test-threads 3`
- files: `src/collection/collector/**`, `src/auth/credential_vault.rs`, `src/auth/credential_keys.rs`, `src/storage/db/identity_and_audit.rs`, `src/storage/db/credential_migration*`, `src/sync/hub_pack/**` and their tests

### M04-T09 Fence every later credential-startup transaction, including failure records after sync waits and resumed rotation
- REV2-CX-M04-T05 finding 1 (`.plan/work/REV2-CX-M04-T05/findings.md`, at b8e132e, landed on Hub main): carry the startup window fence into the composite credential operations and consult it before each later independent transaction or file mutation: the durability-failure record after the barrier wait (`credential_pairs.rs` `record_unavailable_after_barrier_failure` path), the keyring barrier-failure record after a delayed sync (`credential_vault.rs` `record_credential_keyring_barrier_failure`), and Phase B and resumed rotation. The separate authority for permitted exchange settlement stays. A routed-window expiry regression per path that fails before the change.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib credential -- --test-threads 3 && cargo test --locked --lib collector_resilience -- --test-threads 3`
- files: `src/auth/credential_vault.rs`, `src/auth/credential_vault/**`, `src/storage/db/credential_pairs.rs`, `src/storage/db/credential_migration.rs`, `src/auth/credential_migration.rs`, `src/collection/collector/tick.rs` (observer only), and their tests

### M04-T10 Check the startup fence again after BEGIN returns and correct the fence comment
- BACKLOG M04-FENCE-BEGIN: `StartupFencedConnection::transaction_with_behavior` in `src/storage/db/credential_pairs.rs` checks the fence before BEGIN IMMEDIATE or EXCLUSIVE; a busy wait inside BEGIN (up to the busy timeout, longer across a host sleep) is not covered. After the begin returns, check the fence again and drop the transaction (rolled back, nothing written) when it refuses. One regression: the window expires while BEGIN waits on a held write lock; the fenced write must not land.
- The doc comment on `StartupFencedConnection` says what the code does: IMMEDIATE and EXCLUSIVE transactions, `execute` and `execute_batch` on the wrapper ask the fence; Deferred transactions and everything reached through Deref are unfenced and must stay read-only.
- No other behaviour change.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib credential -- --test-threads 3 && cargo test --locked --lib collector_resilience -- --test-threads 3`
- files: `src/storage/db/credential_pairs.rs`, `src/auth/credential_vault/tests.rs`, `src/auth/credential_vault/fixtures.rs`, `src/collection/collector/tests/collector_resilience.rs`


### M04-T11 Expose the intake latency (admitted observation to durable commit) so it can be measured
- The live measurement for M04-T04 cannot report the intake target (at most 250 ms p95 from an admitted observation to its durable commit, excluding upstream delivery) because the Hub exposes no such figure (`.plan/work/M04-T04/measure.md`).
- The service keeps, in memory only, the time from admitting an observation to its durable commit, and reports the count and the p50, p95 and maximum for the current window through an existing read-only operator answer (no new listener, no new file, no durable write, nothing per empty poll). The figures reset when a window opens and on restart.
- The cost on the write path is two clock reads per observation; no lock is held longer than today.
- `.plan/work/M04-T04/measure.sh` reads the figure where it is exposed (the writer updates that script and `measure.md`).
- repo: hub
- verify: `cargo test --locked --lib intake_latency`
- files: the collector's admit-and-commit path, the operator status answer, their tests; `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T04/measure.sh` and `measure.md`

### M04-T12 The live connection to the car drops as a protocol violation and recovers slowly
- Seen on the owner's Mac on <date> with the installed build of 172de47 (`.plan/work/M04-T12/hub-log-<date>-drive.txt`): <drive-times>, seven seconds after the car woke, `stream_outage` with source `protocol_violation`; recovered only at <drive-times> after nine failures (614 s). <drive-times> the drive began on stream evidence; <drive-times> `stream_outage` with `protocol_violation` again, and no recovery before the drive ended at <drive-times>, so much of the drive was collected by reading the car every ten seconds instead.
- The cause is found in the code and the log: which condition the client calls a protocol violation, and what it then does. A message or close that the service sends in normal operation is not a violation and does not cost minutes: the client reconnects promptly inside the window, with a bounded back-off, and the ten-second reads carry on meanwhile. A real violation still stops the stream and is recorded.
- Each outage records a fixed, payload-free reason class, so the next live drive shows what happened without guesswork.
- Tests with the tree's Tesla stub for each condition found. What only a live car can show is listed.
- repo: hub
- verify: `cargo test --locked --lib collector`
- files: the Legacy collector's live connection and its tests, the Tesla stub