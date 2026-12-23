---
id: M00
name: foundation
weight: 8
status: done
---
# M00 foundation
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

No feature work before this milestone is green. Exception: M00-T04 repairs baseline failures in `hub` before M01 admits anything.

## Goal
Hub health at HEAD is measured, not assumed; each repository has a local gate script (no CI by policy) that runs its checks and passes; the Goal 2 programme state after the M2P-250 pause is settled; governance points at this plan with MASTER_PLAN archived; the approved empty folders are cleaned up.

## Definition of Done
- [x] Repository layout gate passes (repo hub): `python3 scripts/verify-repository-layout.py` (evidence: .plan/work/PLAN-v2/evidence.md:5)
- [x] Provenance gate passes (repo hub): `python3 scripts/verify-provenance.py` (evidence: .plan/work/PLAN-v2/evidence.md:6)
- [x] Hub compiles at HEAD (repo hub): `cargo check --locked` (evidence: .plan/work/M00-T02/receipt.md, hub fdf932b, night run 8 November)
- [x] Lint passes (repo hub): `cargo clippy --locked --all-targets -- -D warnings` (evidence: .plan/work/M00-T02/receipt.md, hub fdf932b, night run 8 November)
- [x] Full Hub suite passes once in the night window with a receipt (repo hub): `cargo test --locked` (evidence: .plan/work/M00-T03/receipt.md, hub fdf932b, 3324 passed, 0 failed, 13 ignored, 8 November 23:24-23:45 GMT)
- [x] Compute tests pass (repo hub): `cargo test --locked -p teslatlas-compute` (evidence: .plan/work/M00-T02/receipt.md, hub fdf932b, night run 8 November)
- [x] Protocol package check passes (repo hub): `cd protocol && tools/check` (evidence: .plan/work/M00-T02/receipt.md, hub fdf932b, night run 8 November)
- [x] SDK protocol check, typecheck and tests pass (repo hub): `cd sdk-typescript && npm run protocol:check && npm run build && npm run typecheck && npm test` (build step added, DEC-015; 257 of 257) (evidence: .plan/work/M00-T02/receipt.md, hub fdf932b, night run 8 November)
- [x] Secrets scan passes with only reviewed fixture allowlist entries (repo hub): `gitleaks detect --no-banner --redact` (evidence: merge f067c03 verify, .plan/work/M00-T05/verify.log; REV-M00-T05 approve 0a7909f2)
- [x] Dependency audit has no high or critical findings (repo hub): `scripts/audit-dependencies.sh` (evidence: merge c5eebce verify; REV-M00-T06 approve c419447c; CHK-M00-T06 Rust 1.98.1 pass)
- [x] Hub local gate passes at HEAD (repo hub): `scripts/gate.sh quick` (evidence: .plan/work/GATE-hub-quick/receipt.md, hub fdf932b, 11 of 11 checks exit 0)
- [x] Home Assistant local gate passes: suite, floor suite, ruff and compatibility record (repo teslatlas-home-assistant): `tools/gate.sh` (evidence: merge 889e47f ran the full routed `tools/gate.sh`, .plan/work/M00-T13/verify.log; REV-M00-T13 and REV-M00-T15 approve)
- [x] Workspace local gate passes: shell syntax and plan check (repo workspace): `scripts/gate.sh syntax` (evidence: merge fe71b25, .plan/work/M00-T11/verify.log)
- [x] Governance points at `.plan/`, MASTER_PLAN is archived, obsolete precedence rules are gone and standing rules are kept (repo workspace): `scripts/gate.sh governance` (evidence: merge 8dde286 verify `scripts/gate.sh governance`; REV-M00-T07 approve d95e3364)
- [x] Approved cleanup done (repo workspace): `for d in src sites child-local-files; do test ! -e "$d" && rg -q -F "| $d/ |" .plan/CLEANUP.md || exit 1; done` (evidence: M00-T12, Trash folder teslatlas-M00-T12-20261108T151251Z with MANIFEST.txt; DoD command passed 15:25 GMT)
- [x] Review: Goal 2 jobs owned before M2P-250 are recorded stopped or running, and the V1 phase-5 outcome is recorded (`.plan/work/M00-T01/result.md`) (evidence: REV-M00-T01 approve; 33/43 = 33 obligations and 43 selectors, watchdog = lab G2-1 standing instance)
- [x] Review: sol confirms every tracked path in `hub` and `teslatlas-home-assistant` falls in exactly one ARCHITECTURE.md row (`.plan/work/M00-T08/result.md`) (evidence: M00-T08 round 2, .plan/work/M00-T08/match3.out: 0 gaps and 0 overlaps under pathspec and gitignore readings with the anchoring rows, applied verbatim (DEC-007))

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M00-T01 | Settle Goal 2 programme state after M2P-250 | luna | S | size:S | done |
| M00-T02 | Measure Hub compile, lint, compute, protocol and SDK checks | luna | M | size:M | done |
| M00-T03 | Run the full Hub suite once in the night window | luna | M | size:M | done |
| M00-T04 | Repair baseline failures from T02 and T03 | codex | M | size:M, debug | done |
| M00-T05 | Triage gitleaks findings and allowlist reviewed fixtures | terra | S | size:S | done |
| M00-T06 | Run the dependency audit and fix high or critical findings | terra | S | size:S, debug | done |
| M00-T07 | Archive MASTER_PLAN and point governance at the plan | terra | S | size:S | done |
| M00-T08 | Review the ownership map against the repositories | sol | S | size:S | done |
| M00-T09 | Write the Hub local gate script | terra | M | size:M | done |
| M00-T10 | Write the Home Assistant local gate script | codex | S | size:S | done |
| M00-T11 | Write the workspace local gate script | terra | S | size:S | done |
| M00-T12 | Move the three approved empty folders to the Trash | luna | S | size:S, mechanical | done |
| M00-T13 | Point the Home Assistant compatibility record at the archived receipts | terra | S | size:S, mechanical | done |
| M00-T14 | Point CONTRIBUTING.md at the plan | terra | S | size:S, mechanical | done |
| M00-T15 | Make the Home Assistant suite pass under the routed bytecode cache | terra | S | size:S, debug | done |
| M00-T16 | Let the workspace wrapper run in Plan Creator worktrees | terra | S | size:S | done |
| M00-T17 | Make the lock wrapper release the lock when its command cannot start | terra | S | size:S | done |
| M00-T18 | Resolve symlinked writable roots for Codex workers | terra | S | size:S | done |
| M00-T19 | Use synthetic identity values in hub fixtures | codex | S | size:S | done |

## Acceptance criteria
### M00-T01 Settle Goal 2 programme state after M2P-250
- Lists every job the Goal 2 lead owned before M2P-250 (V1 Claude-1 phase 5, Source20 writer, QD cycle) with state taken from recorded `.pid`/`.done` files only; nothing is stopped or cancelled.
- Records the V1 outcome, the location of the QD `R/` tree, the meaning of "33/43 gates", and the mem-watchdog holder.
- Read-only: no lab, mirror or repository file changes.
- repo: workspace
- verify: `test -s .plan/work/M00-T01/result.md`
- files: `.plan/work/M00-T01/**`

### M00-T02 Measure Hub compile, lint, compute, protocol and SDK checks
- Runs in the `hub/` checkout, once each, under the heavy-build lock, by-day limits and a live memory watchdog: `cargo check --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked -p teslatlas-compute`, `cd protocol && tools/check`, `cd sdk-typescript && npm run protocol:check && npm run build && npm run typecheck && npm test` (DEC-015).
- Receipt lists per command: hub sha, exit code, failing items by path, wall time; no full logs in the result block.
- repo: workspace
- verify: `test -s .plan/work/M00-T02/receipt.md`
- files: `.plan/work/M00-T02/**`

### M00-T03 Run the full Hub suite once in the night window
- One `cargo test --locked` run in the `hub/` checkout between 23:00 and 07:00 GMT, at most one rerun; receipt names failing tests and the hub sha.
- repo: workspace
- verify: `test -s .plan/work/M00-T03/receipt.md`
- files: `.plan/work/M00-T03/**`

### M00-T04 Repair baseline failures from T02 and T03
- Every failure in the two receipts is fixed or recorded with a cause in the result; no test is weakened or deleted to pass.
- Exempt from "M01 first": runs before M01-T05; a failure inside a path M01 admission replaces (`src/auth/**`, `src/storage/**`, `src/application/main/**`) is recorded for M01, not fixed here.
- Clean-room rule holds: fixes in a lab mirror, other-family review before the hub commit.
- repo: hub
- verify: `cargo clippy --locked --all-targets -- -D warnings && cargo test --locked -p teslatlas-compute`
- files: the paths named in the T02 and T03 receipts, within `src/**`, `tests/**`, `compute/**`, `protocol/**`, `sdk-typescript/**`

### M00-T05 Triage gitleaks findings and allowlist reviewed fixtures
- Each of the 25 tree findings and 35 history findings is classified (fixture, hash, test key, real secret) by fingerprint; values never printed; notes in the workspace `.plan/work/M00-T05/`.
- Reviewed fixtures enter `.gitleaksignore` by fingerprint only; any real secret stops the task and goes to G (rotation is G's).
- repo: hub
- verify: `gitleaks detect --no-banner --redact`
- files: `.gitleaksignore`, `provenance-manifest.json` (DEC-006)

### M00-T06 Run the dependency audit and fix high or critical findings
- `scripts/audit-dependencies.sh` runs; high or critical advisories are fixed by a lockfile update or recorded with the reachability argument the script already uses.
- repo: hub
- verify: `scripts/audit-dependencies.sh`
- files: `Cargo.lock`, `Cargo.toml` and the sources and tests that use the `zip` crate (DEC-006: zip 8.6.0 advisories need zip 9)

### M00-T07 Archive MASTER_PLAN and point governance at the plan
- Runs only after G approves plan v2, and after M00-T11.
- `git mv docs/development/MASTER_PLAN.md .plan/archive/MASTER_PLAN.md` (content unchanged; it stays the frozen product definition: Decisions, Targets, Journeys, Authorisations history); references in `AGENTS.md`, `CLAUDE.md`, `README.md` and `docs/**` point at the new path.
- `AGENTS.md` and `CLAUDE.md` name `.plan/STATE.md` and `.plan/master-plan.md` as the plan and status record; the Codex-lead and Claude-manager role text and the rule forbidding plan and status files are removed; every safety, storage, legal and build rule stays word for word.
- repo: workspace
- verify: `scripts/gate.sh governance`
- files: `AGENTS.md`, `CLAUDE.md`, `README.md`, `docs/**`, `docs/development/MASTER_PLAN.md`, `.plan/archive/MASTER_PLAN.md`

### M00-T08 Review the ownership map against the repositories
- Every tracked path in `hub` and `teslatlas-home-assistant` falls in exactly one module row of its repository; mismatches are listed with a proposed row change.
- repo: workspace
- verify: `test -s .plan/work/M00-T08/result.md`
- files: `.plan/work/M00-T08/**`

### M00-T09 Write the Hub local gate script
- `scripts/gate.sh quick` runs layout, provenance, strict name policy, gitleaks, cargo check, clippy, compute tests, protocol `tools/check` and the SDK protocol check, typecheck and tests; `scripts/gate.sh full` adds the full `cargo test --locked` and the dependency audit and refuses to start outside 23:00 to 07:00 GMT; `--dry-run` prints the checks without running them.
- Applies nice 12 and the by-day job and test-thread limits; prints one line per check with its exit code; never pushes, tags or calls GitHub; the new file is classified in `provenance-manifest.json` if no rule covers it.
- repo: hub
- verify: `sh -n scripts/gate.sh && scripts/gate.sh --dry-run quick && python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py`
- files: `scripts/gate.sh`, `provenance-manifest.json`

### M00-T10 Write the Home Assistant local gate script
- `tools/gate.sh` runs `uv run --locked pytest`, `uv run --locked --no-default-groups --group floor pytest`, `uv run --locked ruff check .` and a check that `compatibility/hub.json` matches the bundled profile hash and that every receipt path it names exists; `--dry-run` prints the checks.
- repo: teslatlas-home-assistant
- verify: `sh -n tools/gate.sh && tools/gate.sh --dry-run`
- files: `tools/gate.sh`

### M00-T11 Write the workspace local gate script
- `scripts/gate.sh syntax` runs `bash -n` on `scripts/**/*.sh` and the plan check; `scripts/gate.sh governance` fails unless `.plan/archive/MASTER_PLAN.md` exists, `docs/development/MASTER_PLAN.md` is absent, `AGENTS.md` and `CLAUDE.md` each name `.plan/STATE.md`, the strings "only plan and status record" and "Do not create status" are absent from both (rg exit 1, an rg error fails), and these standing-rule strings are present in `AGENTS.md`: "No vehicle commands", "1Password", "23:00 to 07:00 GMT", "30 GiB", "clean-room" or "Clean-side", "never edit them".
- repo: workspace
- verify: `bash -n scripts/gate.sh && scripts/gate.sh syntax`
- files: `scripts/gate.sh`

### M00-T12 Move the three approved empty folders to the Trash
- G approved (round 2, answer 7): the untracked, empty workspace folders `src/`, `sites/` and `child-local-files/` move to the Trash with a `MANIFEST.txt` (original path, reason, G's approval); first confirm each is untracked and empty, otherwise stop and report. Empty means no file other than Finder `.DS_Store`; empty subdirectories count as empty (DEC-006, CLEAN-02 evidence).
- One `.plan/CLEANUP.md` row each (path, reason, evidence nothing references it, approved G round 2, commit).
- repo: workspace
- verify: `for d in src sites child-local-files; do test ! -e "$d" && rg -q -F "| $d/ |" .plan/CLEANUP.md || exit 1; done`
- files: `src/`, `sites/`, `child-local-files/`, `.plan/CLEANUP.md`

### M00-T13 Point the Home Assistant compatibility record at the archived receipts
- Starts after M00-T10 is merged (DEC-006). `compatibility/hub.json` `test_receipt_paths` name the receipts at their current archive locations (M00-T10 result: `hub/docs/development/archive/2026-09-25-pre-programme/` and `teslatlas-home-assistant/docs/development/archive/`); nothing else in the record changes; the served-profile move stays M07-T03.
- `tools/gate.sh` passes in full: suite, floor suite, ruff and the compatibility check.
- repo: teslatlas-home-assistant
- verify: `tools/gate.sh`
- files: `compatibility/hub.json`

### M00-T14 Point CONTRIBUTING.md at the plan
- `CONTRIBUTING.md` names `.plan/STATE.md` and `.plan/master-plan.md` as the plan and status record and `.plan/archive/MASTER_PLAN.md` as the frozen definition; the old plan link and status procedure (M00-T07 result: lines 7 and 13) are replaced; every other rule stays word for word (DEC-008).
- repo: workspace
- verify: `! rg -n -F 'development/MASTER_PLAN.md' CONTRIBUTING.md && rg -q -F '.plan/STATE.md' CONTRIBUTING.md`
- files: `CONTRIBUTING.md`

### M00-T15 Make the Home Assistant suite pass under the routed bytecode cache
- `tests/test_matrix_live.py::test_receipt_runtime_rejects_unadmitted_source[cached_code]` passes with the machine's routed `PYTHONPYCACHEPREFIX` set (it fails only then, M00-T13 result); the cause is fixed where it lies, with no test weakened, skipped or deleted and no routing variable unset (DEC-008).
- A cause in the integration's runtime code rather than the test stops the task: report blocked naming the module and the cause.
- repo: teslatlas-home-assistant
- verify: `uv run --locked pytest tests/test_matrix_live.py`
- files: `tests/test_matrix_live.py` and its fixtures under `tests/`

### M00-T16 Let the workspace wrapper run in Plan Creator worktrees
- `scripts/dev/run-worktree.sh` accepts the Plan Creator worktrees of hub and teslatlas-home-assistant (`$W/worktrees/hub/<task>`, `$W/worktrees/teslatlas-home-assistant/<task>`; today it refuses them, M00-T06 result) and runs a command there with the same environment as `scripts/dev/run.sh` (Rust 1.98.1, routed caches); every path it accepts today keeps working; nothing else changes (DEC-008).
- The result shows `cargo --version` and `rustc --version` (1.98.1) run through the wrapper in an existing hub Plan Creator worktree.
- repo: workspace
- verify: `bash -n scripts/dev/run-worktree.sh && scripts/gate.sh syntax`
- files: `scripts/dev/run-worktree.sh`

### M00-T17 Make the lock wrapper release the lock when its command cannot start
- `scripts/dev/with-heavy-build-lock.sh -- COMMAND ...` drops the leading `--` and runs COMMAND; today it runs `--` as the command (App M00-T15 round 2) (DEC-009).
- When COMMAND cannot start (not found, not executable, or any error before a child process exists), the wrapper prints the error, releases the lock and exits within seconds: 127 when the command is not found, 126 otherwise. The retain loop stays only for a started child that was interrupted or ended abnormally, as today.
- Everything else is unchanged: exit 75 with the holder record when the lock is held, exit 2 from the storage checks, signal forwarding, and the child's exit code on a normal end.
- A new test script covers a leading `--` with `true` (exit 0), a missing command given by absolute path (exit 127, lock free afterwards), a held lock (exit 75) and a normal command's exit code passing through. It uses a temporary lock under `$TESLATLAS_LAB/locks/`, never the real `heavy-build` lock, and removes only what it created.
- repo: workspace
- verify: `bash scripts/dev/test-with-heavy-build-lock.sh && scripts/gate.sh syntax`
- files: `scripts/dev/with-heavy-build-lock.sh`, `scripts/dev/test-with-heavy-build-lock.sh`

### M00-T18 Resolve symlinked writable roots for Codex workers
- `scripts/dev/codex-shim/codex` runs the next launcher of the same name on PATH after its own directory (compared by physical path), with every `--add-dir DIR` and `--add-dir=DIR` resolved to its physical path (`pwd -P`); every other argument passes through unchanged, including empty arguments and arguments with spaces; a path that is not a directory passes through unchanged; when the arguments contain `-s workspace-write` or `--sandbox workspace-write`, each directory in `PLAN_CODEX_EXTRA_WRITABLE` (colon-separated) is added as a resolved `--add-dir`; with no real launcher found it exits 127 with a one-line error. `scripts/dev/codex-shim/codex2` is a relative symlink to it. Runs under macOS `/bin/bash` 3.2 with `set -u` (no empty-array expansion errors).
- The header states why (Codex refuses a writable root that contains a symlink, and hub and HA reach the plan through a `.plan` symlink, DEC-004) and how to use it: run batch.sh or dispatch.sh with `PATH="<workspace>/scripts/dev/codex-shim:$PATH"`.
- `scripts/dev/test-codex-shim.sh` uses a fake launcher in a temporary directory (no model calls) and covers: a symlinked path and a canonical path, the `=` form, arguments with spaces and an empty argument, a missing directory, the extra-writable variable with and without workspace-write, `codex2` through the symlink, and no real launcher (exit 127); it also runs `bash -n` on both shim files and cleans up only its own temporary directory.
- repo: workspace
- verify: `bash scripts/dev/test-codex-shim.sh && scripts/gate.sh syntax`
- files: `scripts/dev/codex-shim/codex`, `scripts/dev/codex-shim/codex2`, `scripts/dev/test-codex-shim.sh`

### M00-T19 Use synthetic identity values in hub fixtures
- The hub's tracked files hold no identity of the household car: VIN, Tesla EID and VID (including the digit-separated forms), and display name. `src/collection/fake_tesla.rs` gets synthetic values: a well-formed VIN with a valid check digit that is not a real household vehicle, EID and VID numbers of the same digit lengths, the matching VID tag, and a neutral display name. Its comment says the identity is synthetic.
- Every test, Swift test, doc and the fleet-telemetry patch that repeats the name uses the new value or the constant. Behaviour and assertions are otherwise unchanged.
- `src/collection/collector/tests/provider_secret_scrub.rs` is excluded: V1 changes it, and M05-T03's C3-T1 rewrite replaces its fixture and name (DEC-046).
- repo: hub
- verify: `python3 -I -B /Users/owner/dev/source/teslatlas-service/scripts/dev/check-real-identity.py . --exclude src/collection/collector/tests/provider_secret_scrub.rs && CARGO_BUILD_JOBS=3 /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo check --locked --tests`
- files: `src/collection/fake_tesla.rs`, `src/api/fleet_api/tests.rs`, `src/api/owner_api/tests.rs`, `src/import/source_db/reader/tests.rs`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingHubControllerTests.swift`, `packaging/fleet-telemetry-bridge/0001-teslatlas-http-dispatcher.patch`

