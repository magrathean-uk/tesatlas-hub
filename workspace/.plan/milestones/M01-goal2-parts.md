---
id: M01
name: goal2-parts
weight: 12
status: done
---
# M01 goal2-parts
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

Goal 2 resumed, trimmed: the accepted parts stay; from DEC-070 all Hub code is our own and the clean-room ceremony has ended for new work. The finish path is DEC-071: T11 closes, T06 admits V1 and V2, T13 finishes V2 and retires the replaced code, T07 reviews and gates, and T14 (W0) adds the build-lock slots and the own-code check.

## Goal
V1 is finished and accepted, V2 is re-based on it and finished as our own code, the replaced code is retired, and the file sets of parts E, K, S, M, V1 and V2 are admitted into `hub` as reviewed local commits that compile and pass their focused tests.

## Definition of Done
- [x] Review: parts E, K, S and M are accepted by coordinator ruling and transferred into the lab integration candidate (evidence: .plan/work/PLAN-v2/evidence.md:14)
- [x] Review: a per-part checklist and its runner `part-check.sh` replace the QD control runner (M2P-247 to 249) and carry only the controls each part needs (`$TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md`) (evidence: M01-T01 round 3 and M01-T08 round 3 accepted under DEC-012 and DEC-016 after two Codex review rounds each; runner sha256 558f6f0a8743, dispositions 8f9658e76500, selftest 107 of 107, E, K, S and M audit-only clean)
- [x] Review: V1 is accepted by an other-family review at a frozen mirror commit, with a zero-hit fence audit (`.plan/work/REV-M01-T02/result.md`; after its last round the coordinator ruled under DEC-041 to DEC-060, and `.plan/work/REV-V1-R13/result.md` approves at 427a059eb2a0; CLS-V1 round 7 audit 0 open; DEC-064)
- [x] Review: V2 and the retirement of the replaced code are accepted by an other-vendor review at the frozen stack commit (`.plan/work/REV-M01-T06/result.md`) (evidence: one Opus review at 9217497, `.plan/work/REV-M01-T06/findings.md`, one blocking and two minor findings, all closed by M01-T15 at 8775ec8; DEC-078)
- [x] hub `main` equals the reviewed stack commit (repo workspace): `git -C hub diff --quiet "$(cat .plan/work/REV-M01-T06/reviewed-commit.txt)" main` (evidence: hub `main` fast-forwarded to the integrated stack 6daf6cb and pushed, 11 November 2026; reviewed-commit.txt names it)
- [x] Hub compiles after admission (repo hub): `cargo check --locked` (evidence: `.plan/work/M01-T07/gates/check.log` and the suite build at 3057b0f)
- [x] Hub library suite passes after admission (repo hub): `cargo test --locked --lib` (evidence: `.plan/work/M01-T07/gates/stack-3057b0f-lib.log`, 3379 passed and 1 failed; the one failure was a umask-dependent test, fixed by M01-T16 at 6daf6cb where it and the 47 credential_vault tests pass)
- [x] Layout, provenance and strict name policy pass after admission (repo hub): `python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict` (evidence: all three pass at 6daf6cb, 11 November 2026)
- [x] Review: no target in this milestone passed a second failed approach without a G ruling (STATE.md Blockers) (evidence: CT100(q) stopped after two approaches in M01-T11 and was closed under the DEC-071 re-plan by M01-T13)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M01-T01 | Write the per-part checklist and its runner | sol | S | size:S | done |
| M01-T02 | Finish V1 vault and refresh seams in a fresh fenced mirror | codex | L | size:L, cross-cutting, hard | done |
| M01-T03 | Review V1 at the frozen mirror commit | sol | M | size:M | done |
| M01-T04 | Re-base V2a and V2b on accepted V1 | codex | M | size:M | done |
| M01-T05 | Admit E, K, S and M into hub | codex | M | size:M, cross-cutting | done |
| M01-T06 | Admit V1 and V2 into hub | claude-1 | M | size:M, cross-cutting | done |
| M01-T07 | Review the stack (absorbs M01-T12), merge main and run post-admission gates | claude-5 | M | size:M, gate | done |
| M01-T08 | Classify the historic fence hits and record dispositions | sol | M | size:M, hard | done |
| M01-T09 | Audit Codex rollouts for the read-fenced modules and the workspace path | sol | S | size:S | done |
| M01-T10 | Let the Codex shim enable sandbox network for writers whose tests need local listeners | terra | S | size:S | done |
| M01-T11 | Finish V2 entry paths, sign-out, status and logging in the re-based mirrors (closes after stage B continuation 2) | codex2 | L | size:L, cross-cutting, hard | done |
| M01-T12 | Review V2 at the frozen mirror snapshot (dropped, merged into M01-T07 by DEC-071) | sol | M | size:M | dropped |
| M01-T13 | Finish V2 and retire the replaced code | codex2 | M | size:M, hard | done |
| M01-T15 | Close the stack review findings (keyring exposure warning, durability record, release-gated hooks) | claude-5 | M | size:M, hard | done |
| M01-T16 | Fix the one library failure on the combined stack (ct092) | claude-5 | S | size:S, debug | done |
| M01-T14 | W0: build-lock slots, Codex sandbox cargo proof and `verify-own-code.py` | codex2 | S | size:S | done |

## Acceptance criteria
### M01-T01 Write the per-part checklist and its runner
- For each of E, K, S, M, V1, V2: mirror path, focused test filters, the fence-audit command over the writer logs, the mutant scope (changed lines only) and the review lens; nothing else.
- `part-check.sh PART` runs that part's focused tests through `run-mirror.sh` and its fence audit, and exits non-zero on any failure or hit; `part-check.sh independence` does the same for every M05 area mirror `$TESLATLAS_LAB/mirrors/ind-*`.
- States which M2P-247 to 249 artefacts are retired (QD runner, copied drivers, controller, extractor, mediator) and which evidence is kept as-is.
- repo: workspace
- verify: `test -s "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md" && bash -n "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh"`
- files: `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh`, `.plan/work/M01-T01/**`

### M01-T02 Finish V1 vault and refresh seams in a fresh fenced mirror
- Fresh writer session (no resume) in the new mirror `m2v1g` with the stubbed tree and the V1 interface sheet only; auto memory off for Claude writers; diagnostics carry names, paths, hashes and counts only.
- V1 focused tests from the checklist pass; fence audit reports zero hits.
- If this approach fails, one more fresh approach is allowed; a second failure stops V1 and goes to G.
- repo: workspace
- verify: `"$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" V1`
- files: `$TESLATLAS_LAB/mirrors/m2v1g/**`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-V1/**`

### M01-T03 Review V1 at the frozen mirror commit
- Reviewer is the other family from the writer, fresh and read-only, at a recorded tree hash; verdict approve or a numbered gap list.
- Fence audit re-run by the reviewer matches the writer's zero hits.
- repo: workspace
- verify: `test -s .plan/work/REV-M01-T02/result.md`
- files: `.plan/work/REV-M01-T02/**`

### M01-T04 Re-base V2a and V2b on accepted V1
- V2a and V2b apply on the accepted V1 tree: `phase2-build.py` from `.plan/work/PREP-M01-T04/` builds the re-based `m2v2a` and `m2v2b`, REB-API-01 and REB-API-02 are applied, both mirrors build, and the fence scan shows identity hits only (DEC-039). The V2 focused tests move to M01-T11.
- repo: workspace
- verify: `"$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" V2`
- files: `$TESLATLAS_LAB/mirrors/m2v2a/**`, `$TESLATLAS_LAB/mirrors/m2v2b/**`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-V2/**`, `.plan/work/REV-M01-T04/**`

### M01-T11 Finish V2 entry paths, sign-out, status and logging in the re-based mirrors
- Stage B continuation 2 (batch-116) is running and is never cancelled. On `.done` the coordinator files the log and records the frozen-selection counts from its report. No CLS and no fence audit. The m2v2b tree (V1 r13, V2a fold, V2b) is the V2 source for M01-T06 and its output is our own code (DEC-070). Residue (failing frozen tests, a compile break, CT53 if still red) becomes M01-T13 input; there is no further mirror continuation and no DEC-068 option C ledger amendment. T11 closes as done under DEC-070.
- repo: workspace
- verify: `test -s .plan/work/M01-T11/result.md`
- files: `$TESLATLAS_LAB/mirrors/m2v2b/**`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-V2/**`, `.plan/work/M01-T11/**`

### M01-T12 Review V2 at the frozen mirror snapshot
- Dropped by DEC-071: merged into M01-T07, whose single review covers V2, the retirement and rule 1.
- repo: workspace
- verify: `test -s .plan/work/REV-M01-T06/result.md`
- files: `.plan/work/REV-M01-T06/**`

### M01-T13 Finish V2 and retire the replaced code
- Ordinary own-code work on the stacked branch `task/M01-T13-finish-v2` in a hub worktree (rule 1; no TeslaMate source). (a) The V2 frozen selections of the checklist's V2 row pass with exact counts, with the DEC-068 Fleet-witness subset excluded. (b) Remove the replaced IF c1 and c2 halves; resolve the 18 V2, 6 E and 3 V1 `C10_UNAVAILABLE` markers and the 22 hashed ledger entries by deletion or new own code. (c) The 58 stub-panic library failures (DEC-064) pass. DEC-065 to DEC-069 rules become review criteria: no production change beyond the requirement, debug bridges unreachable in production, `Cargo.lock` unchanged unless reviewed. Two failed approaches go to G.
- Runs after M01-T06. Engine: codex2, or codex if it has more weekly headroom (sol xhigh).
- repo: hub
- verify: `rg -n C10_UNAVAILABLE src tests; test $? -eq 1 && cargo check --locked && cargo test --locked --lib && python3 scripts/verify-name-policy.py --strict && python3 scripts/verify-provenance.py`, plus the V2 frozen selections run as plain cargo commands
- files: the V2 transfer paths, `src/auth/legacy_owner_credentials/**`, `src/auth/source_token_envelope.rs` and the stub sites named in the brief

### M01-T14 W0: build-lock slots, Codex sandbox cargo proof and the own-code check
- `scripts/dev/with-heavy-build-lock.sh` gains `HEAVY_BUILD_SLOT=hub|app|all` with lock files `${TESLATLAS_HEAVY_BUILD_LOCK}.hub` and `.app`; unset means `all`, so current callers keep exclusive behaviour and `env.zsh` is unchanged. Each slot runs at 3 jobs, 3 test threads and nice 12 with the watchdog and load guard (DEC-071 item 6). Hub jobs try `hub` and borrow `app` when it is idle.
- Proves `cargo check --locked` inside the Codex sandbox in a hub worktree (the shim adds the routed target directory and the cargo package-cache lock to `PLAN_CODEX_EXTRA_WRITABLE`).
- Adds `scripts/verify-own-code.py` (attribution-marker search over src, tests, protocol, macos and scripts, honouring `scripts/name-policy/allow.json`) and wires it into `scripts/gate.sh`.
- repo: workspace
- verify: `bash scripts/dev/test-with-heavy-build-lock.sh && scripts/gate.sh syntax`; in hub: `python3 scripts/verify-own-code.py`
- files: `scripts/dev/with-heavy-build-lock.sh`, `scripts/dev/test-with-heavy-build-lock.sh`, hub `scripts/verify-own-code.py`, hub `scripts/gate.sh`, hub `scripts/name-policy/allow.json` (only the stale `cleanroom-protected-owner-file` expectation, which fails `verify-name-policy.py --strict` on hub main since DEC-070)

### M01-T05 Admit E, K, S and M into hub
- The admitted file set is the union of the latest accepted round's `transferred.sha256` for each part (integration rounds `E`, `E2b`, `K`, `K2`, `S` to `S4`, `M4`), including application, runtime, migration and fixture files; the union is written to `$TESLATLAS_LAB/v7/G2-4/M2-prep/integration/admitted-M01.sha256` before any copy.
- Applied to `hub` from the integration candidate; new tracked files classified in `provenance-manifest.json`; one local commit per part batch, pathspec only, subject at most 72 characters, body names the proving test; no push.
- DEC-024: the admission widens to the m2demo closure (46 demolition-stub and base files, one extra fixture, two deletions; `.plan/work/ARCH-M01-T05/closure-M01-draft.sha256`), with the Cargo pair rebased on hub main. It stays on `task/M01-T05-admit-ekms`, which is never merged alone; M01-T06 stacks on it, and M01-T07 makes the single merge into main.
- Runs after M00-T04. Runs after M01-T08 passes for E, K, S and M. Before any copy, `part-check.sh` passes for each of E, K, S and M (focused tests in the night window, audit included) with `part-check-dispositions.json` at sha256 0e8ed111fe7c04f37bbd39caf59ae2a86ed4d9de27d592f030fc24f8baa72f83 and `part-check.sh` at ae7dc0e9ad02 (DEC-014, DEC-016, DEC-019, DEC-021; CHK-M01-parts focused tests, audit-only rerun clean on the M01-T09 round-3 runner).
- repo: hub
- verify: `shasum -a 256 -c "$TESLATLAS_LAB/v7/G2-4/M2-prep/integration/admitted-M01.sha256" && cargo check --locked`
- files: every path in the part manifests, within `src/auth/**`, `src/storage/**`, `src/platform/**`, `src/application/main/**`, `src/runtime/diagnostics.rs`, `tests/fixtures/**`, `Cargo.toml`, `Cargo.lock`; plus `provenance-manifest.json`

### M01-T06 Admit V1 and V2 into hub
- Runs after M01-T05. Worktree `M01-T06` on `task/M01-T06-admit-v1v2` from 4f98f22. Diffs m2v2b against its recorded base and copies only product paths (src, tests, fixtures, Cargo pair), never mirror tooling, logs or inputs. Guard: each modified file's mirror-base hash must equal the stack's current hash, otherwise stop with the list. Appends hashes to `admitted-M01.sha256`, classifies new files in `provenance-manifest.json`, commits V1 then V2. Also copies area 12 (`ind-12/round-1`, 6 files) as its own commit (M05-T04 part 1) under the same guard. The copy-time hash check stays in this verify only, because M01-T13 changes copied files.
- repo: hub
- verify: `shasum -a 256 -c "$TESLATLAS_LAB/v7/G2-4/M2-prep/integration/admitted-M01.sha256" && cargo check --locked`
- files: every path in the V1 and V2 transfer manifests, within `src/auth/**`, `src/runtime/**`, `src/application/**`, `src/collection/collector/authentication.rs`, `tests/**`; the six area 12 files; plus `provenance-manifest.json`

### M01-T07 Review the stack (absorbs M01-T12), merge main and run post-admission gates
- (a) The coordinator merges hub `main` (4 commits) into the stack top: a merge commit, no rebase. (b) Freeze: the commit id goes to `.plan/work/REV-M01-T06/reviewed-commit.txt`. (c) One other-vendor review of the stack against `main` in a detached worktree, two lenses in one job: V1/V2 correctness with the DEC-065 to DEC-069 grants and the DEC-068 C5-X8 reading; and the retirement, the main merge and rule 1. Fixes go to a fresh codex job on the T13 branch; at most two rounds. (d) Gates, then fast-forward `main` to the reviewed commit.
- Review: claude-5 (Opus 5.5, xhigh); gates: codex2 terra low. Gates: `cargo check --locked && cargo test --locked --lib && python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict`, plus the V1 Legacy and Collector repeat selections (10 runs each, as DEC-064) once.
- repo: workspace
- verify: `test -s .plan/work/REV-M01-T06/result.md && git -C hub diff --quiet "$(cat .plan/work/REV-M01-T06/reviewed-commit.txt)" main`
- files: `.plan/work/REV-M01-T06/**`

### M01-T08 Classify the historic fence hits and record dispositions
- Inputs: the strict audit-only runs of E, K, S and M under `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check-logs/` (M01-T01 round 2) and the rulings M2P-29 and M2P-72(d).
- Every hit is classified by log sha256 and record as one of: guard literal (a deny-list or check that names fenced words without reading fenced content), path mention without a read, covered by a recorded coordinator ruling (M2P-*, DEC-014), or possible read. Each record carries evidence; nothing quotes code.
- Writes `part-check-dispositions.json` beside the runner and extends `part-check.sh` to honour only exact (log sha256, record, token) entries; every other hit still fails; the selftest covers a changed log hash and an unlisted token.
- A possible read stops the task: report blocked with the records; that part goes to G before admission.
- repo: workspace
- verify: `"$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" selftest && for p in E K S M; do PART_CHECK_AUDIT_ONLY=1 "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" "$p" || exit 1; done`
- files: `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check-dispositions.json`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh`, `.plan/work/M01-T08/**`

### M01-T09 Audit Codex rollouts for the read-fenced modules and the workspace path
- PREP-M01-T02 found that `part-check.sh` audits Codex rollouts with the json pattern family only, which lacks the three read-fenced module names and the workspace path. Both are added to that family; selftest cases prove that a rollout record reading each of them is a hit and that a benign rollout passes.
- The E, K, S, M and V2 audit-only runs are repeated; any new hit in historic logs is classified and dispositioned as in M01-T08, and a possible read stops the task. The runner is replaced atomically (write beside it, then `mv`), because the M01-T02 writer and the part checks may run it meanwhile.
- repo: workspace
- verify: `"$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" selftest && for p in E K S M; do PART_CHECK_AUDIT_ONLY=1 "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" "$p" || exit 1; done`
- files: `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check-dispositions.json`, `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md`, `.plan/work/M01-T09/**`

### M01-T10 Let the Codex shim enable sandbox network for writers whose tests need local listeners
- When `PLAN_CODEX_NETWORK=1` and the arguments select workspace-write, `scripts/dev/codex-shim/codex` adds `-c sandbox_workspace_write.network_access=true` before any `--` terminator. Without the variable, or under read-only, nothing changes. Every other behaviour from M00-T18 is unchanged.
- The header says why (the Codex sandbox denies local listeners, so test suites with local mock servers fail inside it) and states the guard: writer briefs that set it forbid fetching external code, and the fence audit flags fenced names in any command.
- `scripts/dev/test-codex-shim.sh` adds cases for: the variable with workspace-write, the variable under read-only, the variable unset, and placement before `--`.
- repo: workspace
- verify: `bash scripts/dev/test-codex-shim.sh && scripts/gate.sh syntax`
- files: `scripts/dev/codex-shim/codex`, `scripts/dev/test-codex-shim.sh`

### M01-T15 Close the stack review findings
- From the one stack review (`.plan/work/REV-M01-T06/findings.md`; DEC-078). (1) Blocking: when the keyring is found readable by others (mode or ACL) the vault still makes it private, and the fact is stored (a new field in `credential_format_state`, with its migration) so that status, the doctor and the App report `exposureSuspected: true` until the key is rotated; a test opens a 0644 keyring and asserts the warning survives a restart and clears only on rotation. (2) A failed keyring or `secrets/` durability check at open records its cause and `durability = 'unavailable'`, visible in status and `/readyz`; test. (3) The two secret-drop observation hooks in `credential_sign_in/observe.rs` and `buffers.rs` cannot be installed in a release build; a compile-time gate, with the existing tests still passing.
- Runs on the M01 stack beside M02-T02; whoever merges second resolves any textual conflict.
- repo: hub
- verify: `cargo test --locked --lib credential_vault && cargo test --locked --lib credential_sign_in && cargo check --locked --release`
- files: `src/auth/credential_keys.rs`, `src/auth/credential_vault.rs`, `src/auth/credential_vault/**`, `src/auth/credential_sign_in/status.rs`, `src/auth/credential_sign_in/observe.rs`, `src/auth/credential_sign_in/buffers.rs`, the `credential_format_state` schema and migration files, and their tests

### M01-T16 Fix the one library failure on the combined stack (ct092)
- On the combined stack (3057b0f) the full library suite has one failure, every time: `auth::credential_vault::g24_m2_v1::ct092_power_cuts_refresh_rotation_migration` panics at `src/auth/credential_vault/tests.rs:18` because `HubStore::initialize` returns `UnsafeSharedSqlite` for the fixture store. It passed before M06-T01, M02-T03, M01-T15 and hub `main` were merged together. Find which combination causes it and fix the cause: a product fault is fixed in product code with the smallest change; a test fault in the test. Do not weaken the unsafe-shared-store check.
- repo: hub
- verify: `cargo test --locked --lib ct092_power_cuts_refresh_rotation_migration && cargo test --locked --lib credential_vault`
- files: whichever of `src/auth/credential_vault/**`, `src/storage/db/**` and `src/storage/data_recovery/**` the cause is in; list them in the RESULT
