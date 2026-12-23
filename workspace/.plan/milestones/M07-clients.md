---
id: M07
name: clients
weight: 6
status: done
---
# M07 clients
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

Contract first: T01 freezes the served profile set before any other task here, or any task elsewhere on `protocol/**`, `src/api/**`, `src/sync/**`, the SDK or Home Assistant, starts. Delivers the App plan's H1 (T06) and H2 (T07).

## Goal
The served profile set is decided, recorded and stated consistently in code, profiles and docs; Home Assistant calls a served profile and passes its suite and floor suite; the SDK passes its protocol check, typecheck and tests; prepared results invalidate correctly; App v7 receives a frozen contract; a lab Hub serves it to two paired devices with different car grants.

## Definition of Done
- [x] `hub-http-v1@1.3.0` is the profile discovery advertises (repo hub): `rg -n 'HUB_HTTP_PROFILE_ID: &str = "hub-http-v1@1.3.0"' src/api/server.rs` (evidence: .plan/work/PLAN-v2/evidence.md:13)
- [x] Review: the served `hub-http-v1` and `hub-sync-v1` revisions are decided and recorded in DECISIONS.md (`.plan/work/M07-T01/decision.md`) (evidence: DEC-005, G 9 Nov 2026)
- [x] Profile statuses, discovery, the sync selector and protocol docs agree on the served set (repo hub): `cd protocol && tools/check` (evidence: .plan/work/M07-T02/verify.log at hub 1a5eeb8)
- [x] No stale profile claims remain (repo hub): `rg -n "hub-http-v1@1.2.0|Not implemented" src/api/public_query.rs docs/development/v7/hub-http-v1-profile.md; test $? -eq 1` (evidence: rg exit 1 at hub eefa1b1, 9 Nov 2026)
- [x] SDK protocol check, typecheck and tests pass against the served profiles (repo hub): `cd sdk-typescript && npm run protocol:check && npm run typecheck && npm test` (evidence: .plan/work/M07-T04/verify.log, npm 12.1.0 per DEC-037, 257 tests)
- [x] Home Assistant suite passes on a served profile (repo teslatlas-home-assistant): `uv run --locked pytest` (evidence: teslatlas-home-assistant .plan/work/M07-T03/verify.log at e022199)
- [x] Home Assistant floor suite passes at the minimum Home Assistant version (repo teslatlas-home-assistant): `uv run --locked --no-default-groups --group floor pytest` (evidence: same verify.log at e022199)
- [x] Review: the Home Assistant compatibility record (`compatibility/hub.json`) matches its bundled profile hash, every receipt path exists, and `uv run --locked ruff check .` passes (evidence: .plan/work/REV-M07-T03/result.md round 2 approve; ruff in verify.log)
- [x] Prepared results are invalidated by a correction, a deletion and a restore-generation change, and a client never matches a stale prepared result (journey 6, Hub side) (repo hub): `cargo test --locked --lib journey6_invalidation` (evidence: .plan/work/M07-T05/verify.log at hub eefa1b1)
- [x] Review: H1 frozen contract for App v7: profile ids and revisions, conformance fixture paths and hashes at a recorded hub commit, token, grace-rotation, logout, pagination and cursor rules, change procedure (`.plan/work/M07-T06/contract.md`) (evidence: .plan/work/REV-M07-T06/result.md, approve, contract sha256 1e926f542d1b)
- [x] Review: H2 journey 6 on a lab Hub at the reviewed build: pairing, two devices with different car grants, rotate, revoke one while the other keeps working across current, history, packs and cursors, a car-A device gets 404 for a car-B digest, HA reads unchanged (redacted attestation `.plan/work/M07-T07/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M07-T07/`) (evidence: `.plan/work/M07-T07/receipt.md`, 77/77 steps PASS at hub fadcafc, release sha256 e62b51c91bdb; Node client car A and the HA CurrentHubClient adapter car B. Not exercised: grace expiry and max-lifetime rotate without a clock control, and the HA core harness. Both are in BACKLOG)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M07-T01 | Decide and record the served profile set | sol | S | size:S | done |
| M07-T02 | Apply profile statuses and fix stale profile claims | codex | S | size:S | done |
| M07-T03 | Move Home Assistant to a served profile and fix its compatibility record | codex | M | size:M | done |
| M07-T04 | Run the TypeScript SDK against the served profiles | terra | S | size:S | done |
| M07-T05 | Invalidate prepared results on correction, deletion and restore | codex | M | size:M | done |
| M07-T06 | Write the frozen contract for App v7 (H1) | sol | S | size:S | done |
| M07-T07 | Run journey 6 on a lab Hub (H2) | terra | M | size:M, gate | done |

## Acceptance criteria
### M07-T01 Decide and record the served profile set
- States which of `hub-http-v1` 1.2.0 and 1.3.0 and `hub-sync-v1` 1.3.0, 1.4.0 and 1.5.0 are served, candidate or retired, with evidence (`src/api/server.rs:101`, `src/api/server/hub_sync_v1.rs:11`, profile statuses) and G's ruling on the App-facing sync revision; proposes the DECISIONS.md entry the orchestrator records.
- Runs right after M00; prerequisite of T02 to T07, M06-T04 and the App plan's M02.
- repo: workspace
- verify: `test -s .plan/work/M07-T01/decision.md`
- files: `.plan/work/M07-T01/**`

### M07-T02 Apply profile statuses and fix stale profile claims
- Profile `status` fields, discovery constants, selector and protocol docs match T01; stale 1.2.0 comments and the "Not implemented" line are fixed; generated profiles rebuilt by the protocol tools.
- repo: hub
- verify: `cd protocol && tools/check`
- files: `protocol/**`, `src/api/public_query.rs`, `src/api/server.rs`, `src/api/server/hub_sync_v1.rs`, `docs/development/v7/hub-http-v1-profile.md`

### M07-T03 Move Home Assistant to a served profile and fix its compatibility record
- `PROFILE_ID` names the served `hub-http-v1` revision; the bundled profile and SHA256SUMS match; `compatibility/hub.json` hash and `test_receipt_paths` are correct; suite, floor suite and ruff pass.
- Runs after T02.
- repo: teslatlas-home-assistant
- verify: `uv run --locked pytest && uv run --locked --no-default-groups --group floor pytest && uv run --locked ruff check .`
- files: `**`

### M07-T04 Run the TypeScript SDK against the served profiles
- Protocol check, typecheck, unit and script tests pass; any fixture drift from T02 fixed in the SDK only. Runs after T02.
- repo: hub
- verify: `cd sdk-typescript && npm run protocol:check && npm run typecheck && npm test`
- files: `sdk-typescript/**`

### M07-T05 Invalidate prepared results on correction, deletion and restore
- A correction or deletion invalidates every prepared result that used the changed data; a restore-generation change invalidates all of them; clients apply data and invalidations before matching; test `journey6_invalidation`. Runs after T02.
- repo: hub
- verify: `cargo test --locked --lib journey6_invalidation`
- files: `src/sync/**`

### M07-T06 Write the frozen contract for App v7 (H1)
- Profile ids and revisions from T01, conformance fixture paths and sha256 at a recorded hub commit, per-device token lifetime, grace rotation, self-revoke and logout, pagination and cursor rules, and the change procedure; no App code. Runs after T02.
- repo: workspace
- verify: `test -s .plan/work/M07-T06/contract.md`
- files: `.plan/work/M07-T06/**`

### M07-T07 Run journey 6 on a lab Hub (H2)
- Against a lab Hub on the reviewed build serving exactly the T06 contract on restored or synthetic data: the Node reference client and HA paired with different car grants; pairing, rotate, sync, revoke one while the other keeps working; cross-car digest returns 404.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M07-T07/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M07-T07/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M07-T07 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M07-T07/**`, `~/dev/machine/records/teslatlas/hub-evidence/M07-T07/**`
