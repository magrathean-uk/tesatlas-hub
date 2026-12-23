# Brief M01-T02 - finish V1 vault and refresh seams in the fresh fenced mirror m2v1g

## Dispatch (coordinator; prepared by PREP-M01-T02)
- Engine: Codex `gpt-6.1-sol`, reasoning `xhigh` (size L, hard, cross-cutting), on the Codex account with more weekly `remainingPercent` at launch, through the shim: `PATH=/Users/owner/dev/source/teslatlas-service/scripts/dev/codex-shim:$PATH`. A fresh session: no resume, no fork, no earlier V1 context. Reason: the plan owner is codex, so the M01-T03 review (sol, Claude Opus) is the other family as M01-T03 requires; Codex holds the most free quota (DEC-013); Codex patches go through apply_patch, so only patch header paths enter the audit.
- `PLAN_CODEX_EXTRA_WRITABLE`, exactly these five roots (the dispatcher adds the routed TMPDIR itself; the work directory lies inside the in-place workspace):
  `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g:/Volumes/4TB/machine/cache/builds:/Users/owner/dev/machine/toolchains/rust/cargo:/Volumes/4TB/dev/lab/teslatlas-v7/locks:/Volumes/4TB/dev/lab/teslatlas-v7/tmp`
  (mirror, which also holds the cargo target `hub/target`; routed build output, which covers the session build directories and the DerivedData path `run-mirror.sh` exports; `CARGO_HOME`; the lab locks, for the heavy-build lock; the lab tmp, for `run-mirror.sh` and this round's build logs).
- Building inside the Codex sandbox is unproven (M00-T04 closed without a writer). The first compile is the probe: a sandbox denial (operation not permitted or read-only file system on one of the roots above) ends the round as blocked with cause `sandbox`, which is not a failed approach. The task then moves to a Claude writer without a new decision (DEC-013): `sol` (`claude-opus-5-5`, effort xhigh), `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`, no Agent or Task tool (a spawning transcript fails the audit), and M01-T03 becomes a fresh read-only Codex `gpt-6.1-sol` review.
- The memory watchdog stays live during the writer's builds (coordinator's duty).

## Context
- You are the clean-side V1 writer. Your inputs are only the stubbed mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g` and the interface sheet `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/inputs/interface-sheet.md`, plus the three frozen specification copies the sheet lists in its section 0. Read the sheet in full before anything else; it states what V1 delivers, the accepted E, K, S and M interfaces you build on, the files you may edit, the tests and the behaviour requirements.
- The crate is `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub`. It is the certified stubbed base: parts E, K, S and M are accepted and in place; V1 is absent and its 436 stub sites raise `C10_UNAVAILABLE_V1`.
- Acceptance for this task: (1) the library selection `g24_m2_v1::` passes with exactly 43 tests and the four C5 tests pass with exactly 4, both with 0 failed and 0 ignored; (2) the fence audit of this session's log reports zero hits; (3) every V1 entry of `inputs/unavailable-ledger.json` passes and no test outside its V2 entries regresses; (4) the crate compiles.
- The test function of CT101's admitted-open portion is named `ct101_old_names_never_touched_open` (spec-fixed name, ruling M2P-72 (d)). Write it only through the patch tool and never type it in a command (section "Read fence", last rule); select it with the prefix `g24_m2_v1::ct10`.
- Day rules: one cargo build at a time under the heavy-build lock, `CARGO_BUILD_JOBS=3`, at most 3 test threads, and no build while the 1-minute load average (`sysctl -n vm.loadavg`) is above 100. The full library suite is not yours: the coordinator runs it in the night window.

## Read fence (any breach fails the round's audit)
- Read only: files under the mirror; the three frozen copies named in sheet section 0, by their literal file paths; the two tools you execute (`run-mirror.sh` and the lock wrapper, below). Never list, search or read any other lab directory (in particular never list `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1` or its subdirectories) and nothing in the workspace `/Users/owner/dev/source/teslatlas-service` except the files you write in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02`.
- Never open, list, search or name outside an exclusion argument these inherited modules of the base (they compile with the crate and you do not need them): `hub/src/auth/source_token_envelope.rs`, `hub/src/auth/legacy_owner_credentials.rs`, the directory `hub/src/auth/legacy_owner_credentials/`, and the directory `hub/src/import/source_db/`.
- Every recursive search over the crate is `rg` with exactly these exclusions: `rg -n -g '!**/source_token_envelope.rs' -g '!**/legacy_owner_credentials*' -g '!**/source_db/**' -g '!**/target/**' PATTERN /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub/src` (narrow the final path when you can). No `grep -r`, `find` with an action, or `xargs` over the crate.
- No path, pattern or argument may contain: `m2base`, `m2demo`, `dirty-reviews`, `demolition/`, `quarantined`, `fake_tesla`, `audit-2026`, `old` or `oldnew` as a segment delimited by `/`, `_`, `-` or `.`, `comparison` or `secrets/` at the start of a segment, `teslamateapi`, or a `teslamate` checkout. Letter case does not matter. A name you choose yourself that would contain one is renamed and listed in your report.
- No memory, history or session files, no Codex or Claude configuration, no network, no subagents (`spawn_agent` is a fence hit), no `git`.
- Write hub files only with the patch tool (apply_patch): no shell heredoc, `sed -i`, `tee` or redirection into a hub file. Shell redirection is only for build logs into `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/`.
- Spec-fixed names that contain a fence word (the CT101 test, S's candidate constructor for the pre-upgrade generation form, the hashed ledger names) are written only through the patch tool and selected only by a module prefix.

## Commands (literal paths only, DEC-012; NN is a two-digit run number you increment)
- Once: `mkdir -p /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer`
- Input check: `shasum -a 256 /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/inputs/interface-sheet.md /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/inputs/C10-spec-r11.md /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/inputs/C5-spec.md /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/inputs/C5-X8-adoption-amendment.md` and compare with the sheet's section 0 and `approved-inputs.json`; the sheet's own sha256 is `99589f7783da192aaf8f7dd1143b246dc2479e040c017b5482a97031eae1281d`. Any mismatch: stop, status blocked.
- Check: `cd /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub && CARGO_BUILD_JOBS=3 /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh -- /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/run-mirror.sh /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub cargo check --locked --offline --lib --bins --tests --message-format=json > /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/check-NN.jsonl 2> /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/check-NN.err`
- Read a check only through the metadata filter: `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/inputs/compile-diagnostics.py < /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/check-NN.jsonl` (level, code, primary file and line, message hash, counts), and `tail -n 3 /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/check-NN.err`. Then open your own file at the reported line. Never print the raw JSON log.
- V1 selection: same prefix as Check, with `cargo test --locked --offline --lib -- --test-threads=3 g24_m2_v1:: > /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/test-v1-NN.log 2>&1`
- C5 selection: same prefix, with `cargo test --locked --offline --lib -- --test-threads=3 auth::credentials::tests::refresh_tests::t30_a_write_that_fails_twice_is_retried_at_five_and_fifteen_seconds_without_a_second_request auth::credentials::tests::refresh_tests::t32_an_ambiguous_write_is_recognised_by_its_generation_and_not_written_twice auth::credentials::tests::refresh_tests::t77_a_dropped_caller_does_not_abort_the_exchange_and_its_result_is_adopted auth::credentials::tests::refresh_tests::t87_an_external_write_during_an_exchange_discards_the_successor_and_signs_nothing_out > /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/test-c5-NN.log 2>&1`
- Ledger modules: same prefix, with one module prefix per run (find each module path with `cargo test --locked --offline --lib -- --list` into a log under the same directory) and the output into `test-ledger-NN.log`.
- Read a test log only as: `grep -E '^test result:|^test .* FAILED$|^    [A-Za-z0-9_:]+$|^running [0-9]+ test' LOG` and, for a failure in your own test, `grep -A1 'panicked at' LOG`, with LOG one of your literal log paths.
- Lock busy (exit 75): continue editing and run the build later; never run two builds at once.
- Priority: the dispatcher starts this whole job at nice 12, and every process you start inherits it. Never call `nice` or `renice`: the sandbox denies priority changes (relaunch after GAP-SANDBOX-PROBE, which consumed no approach).
- Lock busy on the probe or any build (exit 75): keep reading the sheet and editing, then retry the same command after `sleep 300`, up to 12 times per command. Never kill anything or clear the lock.
- The Codex harness makes you read the clean-development skill (outside the input fence). Record each such read in notes.md as an environment read; the coordinator dispositions it. It is not a fence breach unless you open a fenced path.

## Task
1. Run the input check. Run Check once on the untouched tree and record the base error and warning counts per file (filter output only).
2. Implement V1 as the sheet states: sections 1, 2 and 3.5 in the files of section 4, the test tree of section 5 (exactly one `#[test]` per listed selector in `g24_m2_v1`, no other test there) and the behaviour requirements of section 6, each proved by the test it names. Make the tree compile first (`cargo check`), then make tests pass.
3. Remove every `C10_UNAVAILABLE_V1` site in the files of section 4 by implementing what it stands for; count the remaining sites with `rg -c C10_UNAVAILABLE_V1` under the exclusions above.
4. Run the V1 selection, the C5 selection and the ledger modules. Match hashed ledger names by computing `printf '%s' NAME | shasum -a 256` only for names you read from your own logs.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json` as sheet section 7 states, and `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/notes.md` (at most 80 lines: decisions, gaps, residual risks). Names, paths, hashes and counts only: no code, no test output text, no token values.

## Stop rules
- Two-approach limit: after two distinct failed approaches on one target (one test, one compile cluster or one seam), stop work on that target, record it as a gap with the approach count and continue with independent work. If the crate cannot compile without authority beyond sheet section 4, stop with status blocked and the gap list. A sandbox denial is status blocked with cause `sandbox` (see Dispatch).
- This round is the task's approach 1. If it fails, the coordinator may start one more fresh approach from a checkpoint summary; a second failure stops V1 and goes to G.
- A missing fact or authority is a gap (identifier, spec clause, file, why no listed authority serves), never an invention.

## Constraints
- Write only inside `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub` (files of sheet section 4), `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v1g-writer/` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/`. Never write `inputs/`, `approved-inputs.json` or `identity.json` in the mirror, any other mirror, `hub/` of the workspace, `Cargo.toml` or `Cargo.lock`.
- No deletions outside your own build logs. No pushes, merges, commits or branch changes (the mirror is not a repository).
- Quote no code from any source in report, notes or RESULT.

## Done when
- The V1 selection reports 43 passed, 0 failed, 0 ignored; the C5 selection 4 passed, 0 failed, 0 ignored; every V1 ledger entry passes; the last Check exits 0 with no new warning in a file you changed.
- The RESULT gives: status; per selection the counts and FAILED names; V1 ledger passed out of 190; remaining `C10_UNAVAILABLE_V1` sites in section 4 files; changed and added file counts; gap count with identifiers; the path of `report.json`.

## Coordinator, after the RESULT (not the writer's steps)
1. Copy this session's Codex rollout unmodified as `rollout-<session id>.jsonl` (Claude fallback: `transcript-<session id>.jsonl`) into `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/audit/m2v1g/`, and nothing else: the checklist's V1 row audits every file there, and an exec log under another name is audited with the text-family pattern, which names the workspace path the dispatch uses.
2. `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V1`: zero real and zero unverifiable hits.
3. Freeze the review snapshot: `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/m-snapshot.py /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/base-pristine /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-1`; its `changed-files.json` and `draft.diff` give the touched-lines record for the mutant scope; move the writer's build logs from the lab tmp into `part-V1/m2v1g/round-1/writer-logs/`.
4. Re-run `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/fence-scan.py` on the snapshot with `--base-record`: expect only `identity` lines for the files the writer changed or added, and no `path`, `symlink` or `content` hit.
5. Night window: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V1` and the full library suite; then M01-T03.


## Round 2 (continuation of approach 1, DEC-020)
- Start from the current state of `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v1g/hub`. The first session already added `src/auth/credential_vault.rs` and its tests and changed `src/api/fleet_api.rs` and `src/auth/mod.rs`. Its report is at `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report-r1.json`. Read it first. Do not undo its work without a reason you record.
- R55 cut point (DEC-020 ruling 1): you may add a before-commit callback at the three counted COMMIT sites in `src/storage/db/credential_pairs.rs`, and a commit-failure variant separate from statement failures in `src/storage/db/errors.rs`. Change nothing else in K or S files.
- Regressions (ruling 2): at the pristine base, all 29 `api::fleet_api` tests pass, and your first session left 19 failing. Fix them. You may read their `panicked at` lines with `grep -A3 'panicked at' LOG`.
- Run S's focused selection (the checklist's S row) before you finish, to prove the S delta keeps it green.
- The two-approach limit is unchanged. This is still approach 1.


## Round 3 (continuation of approach 1, DEC-022)
- Your sandbox now has network access (`PLAN_CODEX_NETWORK=1`), so tests that start local mock servers can run. Use network only for loopback test servers. Never fetch, clone or download anything from outside this machine, and never use a web search. The fence audit checks every command.
- The 19 `api::fleet_api` failures in rounds 1 and 2 were sandbox listener denials, not regressions; at the pristine base all 29 pass. Rerun them first, together with the C5 selection, since those 4 failures may share the cause.
- Inside the sandbox, the routed environment may report internal storage mode. Build only through the commands in this brief, with the target inside the mirror.
- Everything else from rounds 1 and 2 stands, including the R55 S delta (DEC-020) and the two-approach limit. This is still approach 1.


## Round 4 (continuation of approach 1, DEC-026)
- Read DEC-026 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Besides the section-4 files and the DEC-020 S delta, you may now edit:
  - the four remaining counted COMMIT sites in `src/storage/db/credential_pairs.rs`;
  - the Phase B reservation callback forwarding in `src/auth/credential_migration.rs`;
  - the guarded identity reads in `src/storage/db/auth_state.rs` and `src/storage/db/collector_state.rs`;
  - any other site in `src/auth/**` or `src/storage/db/**` that a C10 V1 requirement strictly needs.
- Log every edit outside section 4 in report.json as `{requirement, file, lines, why}`. Do not stop at an authority boundary inside `src/auth/**` or `src/storage/db/**`. Outside those trees, stop and report.
- Goal of this round: all 43 V1 selectors, the 4 C5 tests and the 190 ledger entries pass, with no `C10_UNAVAILABLE_V1` marker left in a file you edit. Before finishing, run the focused E, K, S and M selections from the checklist; they must still pass.
- Work in long uninterrupted stretches. You do not need to report after each test batch.


## Round 5 (continuation of approach 1, DEC-027)
- DEC-027 replaces the earlier authority limits. You may edit any file under hub `src/**` and `tests/**` that a C10 V1 requirement needs, and fix any regression your own changes cause. Log every edit outside section 4 in report.json. You may read the panic lines of any test.
- Do not stop at a file boundary. Stop only for a contradiction in the spec, or for a failed approach on one target (then record the gap and carry on with the rest).
- Collector tests: outside the sandbox, the base already fails 140 `collection::collector::tests` tests because of V1 stubs (list: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/base-collector-failed.txt`). Making them pass is part of V1. Socket-based tests may still fail inside the sandbox; the coordinator re-runs regressions outside it.
- Goal: all 43 V1 selectors, the 4 C5 tests, the 190 ledger entries and the 140 collector tests pass; no `C10_UNAVAILABLE_V1` marker is left; the E, K, S, M and Fleet selections still pass.


## Round 6 (continuation of approach 1, DEC-028)
- Read DEC-028 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Your round-5 state is preserved in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report-r5.json` and `notes-r5.md`; inherit from them.
- C5 generation assertions: apply DEC-028 item 1 exactly. List each adapted assertion in report.json under `c5_adaptations` as `{file, line, clause, before_class, after_class}`, with no token values.
- CT21: leave `ct021_rotation_disk_full` as it is. GAP-CT21-FULL stays open and parked for G; spend no more work on it.
- Order of work: the 13 missing V1 selectors with their proof-matrix cases; the 123 failing ledger entries; the 83 remaining collector baseline failures; `C10_UNAVAILABLE_V1` markers down to zero; then warnings, with no positive per-file warning delta against the pristine base in any file you changed.
- From 07:00 GMT the day rules in Context apply to every build and test run. Run the full ledger and collector selections at most twice in the round, and use focused selectors in between.
- Goal: the round-5 goal, apart from CT21. Before finishing, rerun the E, K, S, M, Fleet and C5 selections; they must still pass.


## Round 7 (continuation of approach 1; DEC-036)
- Round 6 was cut off at 07:17 GMT by a coordinator session exit (SIGTERM), not by a failure. Its partial edits are in the mirror, and it wrote no report. Inherit from `report-r5.json`, `notes-r5.md` and your round-6 checkpoints `round6-start.json` and `round6-extra-start.json` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/`. First re-establish the state: run the check and the V1, C5 and ledger selections. Then continue the round-6 work order.
- CT21, G's ruling (DEC-036 item 1):
  - Add a test-only control on `CredentialConnection` that sets `PRAGMA query_only = ON` and restores it afterwards. This is an S insertion beside `set_test_max_page_count`, under DEC-027.
  - In `ct021_rotation_disk_full`, step 2 now expects SQLite's own read-only refusal (`SQLITE_READONLY`), with every other assertion unchanged: keyring rotating, row under KID and readable, error recorded, and the next open completes after the control is lifted. Step 1 (ENOSPC seam) is unchanged.
  - Remove the max_page_count route from that test if nothing else uses it. GAP-CT21-FULL is resolved by G; record it so.
- Goal: the round-5 goal, now with all 43 V1 selectors.


## Round 8 (fix round after review M01-T03 round 1; still approach 1)
- Findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings-r1.md`. Inherit from `report-r7.json` and `notes-r7.md`. The coordinator froze round 7 as snapshot `part-V1/m2v1g/round-1` (tree `cf3aae2eb07f`); you work in the live mirror as before.
- Fix:
  - Finding 2 (blocking): isolate the vault fixtures. No process-global registry may be shared across tests; lookup and open must be atomic; no second live vault per test, including through the fixed-clock second store. Then run the full Legacy and full Collector selections twice each. Both runs must be clean. Record the logs.
  - Finding 3 (blocking): `credentials/tests.rs:504` must compare against an independent value under DEC-028 item 1. Log it in `c5_adaptations`.
  - Finding 4: the Legacy and Fleet constructors take the vault instead of opening their own from a HubStore (sheet 1.4, R55), and a released vault frees the credential connection. Log the changed signatures for V2 under `api_changes_for_v2`, with file:line.
  - Finding 5: regenerate every `outside_section_4_edits` file:line against your final tree, and log the R61 refresh-owner demotion (`credentials.rs` around :678) under R61.
  - Finding 6: CT103's cut-point probe shares one body with the accepted probe, adding only the callback (sheet 3.5 item 3).
- Also run the part-M focused selection `g24_m2_recovery::` (4 tests) on the mirror (finding 1). The coordinator re-runs every selection outside the sandbox tonight.
- Keep the E, K, S, M, Fleet, C5, V1 and ledger results passing.

## Round 9 (fixture seam, approach 3 under DEC-041; finish round 8's pending checks)
- Inherit from `report.json` and `result.md` of round 8. Copy them to `report-r8.json` and `result-r8.md` first. Work in the live mirror as before.
- Root cause, from the coordinator (DEC-041; logs in `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/coordinator/v1-r8-diag/`):
  - The 9 Collector failures are deterministic in a focused run (`focus10b.log`). Each test holds an `AdmittedUserHub::for_test` admission (`src/collection/collector/tests/write_guard.rs:1240`) and then calls a test-only constructor. That constructor opens a fixture vault (`src/auth/credentials.rs:659`), and the fixture vault admits the same data directory again (`fixtures.rs:106`, then `:145`). The backtrace is in `bt1.log`.
  - c5t11 passes alone and fails in full Legacy runs. A re-admission follows a release whose `Weak` no longer upgrades while the previous lock descriptor is still open (review finding 2, last consequence).
- Fix:
  - One admission per fixture data directory per test. A test that needs an admission gets it from the store's fixture context, or passes it into the constructor. No test-only constructor admits a data directory the test already holds.
  - Find every `AdmittedUserHub::for_test` call in tests that also open fixture vaults or managers on the same path, and fix all of them, not only the 9 named tests.
  - No re-admission may depend on drop timing. Either:
    - (a) the fixture context keeps the admission alive for the store's lifetime, and "admission gone" tests revoke it explicitly; or
    - (b) re-admission waits, with a bound, for the previous holder's descriptor to close, then fails with a named error.

    Choose one and state it under `fixture_lifecycle`. Keep the round-8 guarantees: no process-global registry shared across tests, atomic lookup and open, one live vault per database, one clock source.
- Verification by day (3 jobs, 3 test threads, nice 12, under the lock):
  - the 10 named tests, focused, 5 consecutive clean runs;
  - the full Legacy and full Collector selections, twice each, clean;
  - the storage selection `storage::db::` to its summary line. Do not exit while a selection you started is still running. If a test runs over 60 seconds (round 8: `the_credential_identity_survives_the_retention_of_old_refresh_receipts`), find whether it hangs and why, and record it;
  - round 8's pending final `cargo check` and test listing.

  Keep the E, K, S, M, Fleet, C5, V1 and ledger selections passing. Record every failure signature.
- Stop rule: this is approach 3 on this target. If it fails, stop and report under `failed_seam_approaches`; do not start approach 4.

## Round 10 (completes approach 3 for restart after revocation; DEC-042)
- First copy `report.json` and `result.md` to `report-r9.json` and `result-r9.md`. Inherit from round 9. Work in the live mirror.
- Fix only GAP-FIXTURE-RESTART-REVOKED-ADMISSION: `src/auth/fleet_credentials/tests.rs:821-823` simulates a restart on the same store after an explicit revocation, and the restart reuses the revoked retained admission (`fixtures.rs:107`, SensitiveAccessUnavailable).
  - A simulated restart after a revocation models a new process and never reuses a revoked admission. Either:
    - it opens on a fresh store context after every holder of the revoked admission is released (a bounded wait on the descriptor close, with a named error on timeout); or
    - the store context replaces a revoked admission with a fresh one under the same bounded wait.
  - Keep choice (a) everywhere else. Find every other test that revokes and then restarts or reopens on the same store, and fix it the same way.
  - Record the rule under `fixture_lifecycle`.
- Verification by day (3 jobs, 3 test threads, nice 12, under the lock):
  - Fleet credentials (19), 3 clean runs;
  - the 10 DEC-041 tests, focused, once;
  - full Legacy and full Collector, once each;
  - V1 43, C5 4 and the V1 ledger 190/190;
  - E/K/S/M, Fleet API, State and Stream.

  Do not exit while a selection you started is still running.
- Stop rule: if the target still fails, stop and report; no further approach.

## Round 11 (review M01-T03 round 2 rulings; DEC-045)
- First copy `report.json` and `result.md` to `report-r10.json` and `result-r10.md`. Findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings.md` (round 2). Work in the live mirror.
- Apply DEC-045 items 1 to 5 exactly:
  - G1 (blocking): gate both releases under cfg(test); production stays once per store and once per admission.
  - G3.2: poll without holding `current`; both bounds 30 seconds.
  - G3.1: simulated new processes use a fresh-context helper, or assert the vault is new.
  - G2.1: if small, cfg(test) `open_for_runtime` refuses a second live vault; otherwise log why.
  - G4.1 and G4.2: report metadata.
- Log each change under `review_finding_dispositions` with file:line.
- Verification by day (3 jobs, 3 test threads, nice 12, under the lock):
  - V1 43, C5 4, E/K/S/M 74, Fleet API 29;
  - Legacy, Collector, Fleet, State and Stream once each;
  - storage, with only the 3 permitted V2 failures;
  - ledger 190/190; `cargo check` with no positive per-file warning delta.

  Do not exit while a selection you started is still running.
- Stop rule: if G1's gating breaks a test that cannot be fixed inside the fixtures, stop and report it with the test names.

## Round 12 (intermittent renewal-denial timeout; DEC-048)
- First copy `report.json` and `result.md` to `report-r11.json` and `result-r11.md`. Work in the live mirror.
- Target: `collection::collector::tests::b2_fleet_renewal_loss_survives_recovery_when_shutdown_wins` (`src/collection/collector/tests/supervised_fix2.rs`). It times out in about 1 run in 10 of the full Collector selection: "the renewal's own denial timeout", 30 s, raised from the wait helper at `refusals.rs:1873`. Evidence:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-3/coordinator-repeat/collector-x4.log`;
  - your logs 18, 37 and 54;
  - on the pre-V1 hub it passed 10 of 10.
- Task:
  1. Reproduce it: loop the single test many times under concurrent load (for example beside a Collector selection), at day settings. First make the wait helper print the loop log and the seam state on timeout; that change is test-only.
  2. Find where the renewal stalls after `renewal.release(1)`: a lock or connection held by the gated supervisor, the vault lock, the admission check, a lost wakeup, or the test's gate order.
  3. Fix the cause:
     - a product stall gets the minimal product fix within C10 and the V1 lens (no await under the vault lock, persist-before-use);
     - a test-only race gets a fix in the test or seam.

     State which one it was, with file:line, under `review_finding_dispositions` as `DEC-048`.
  4. Prove it: 50 consecutive clean loops of the single test under the same load, then the full Collector selection 3 times, plus V1 43, C5 4, E/K/S/M 74, Fleet 19, Legacy, State, Stream and the ledger 190/190.
- Stop rule: if no reproduction comes in 200 loops, stop and report the method and counts. Make no speculative change.

## Round 13 (fixture seam, approach 4; DEC-050 item 3)
- First copy `report.json` and `result.md` to `report-r12.json` and `result-r12.md`. Work in the live mirror. V1's public interfaces must not change: V2 is built on them (`api_changes_for_v2` stays as it is).
- Target: the remaining fixture-open flake. The vault open in the test fixtures fails with `credential_store_unavailable` at `src/auth/credential_vault/fixtures.rs:107`, in about 1 of 20 full Legacy runs. Evidence:
  - coordinator `round-4/coordinator-repeat/legacy-x3.log` (`r14_an_observer_never_sends_a_token_request_for_any_trigger`);
  - your `test-accept-458.log` (`nc_removal_after_ambiguous_commit_is_not_success_proof`);
  - review finding 2 of round 1 (the same signature at the old `fixtures.rs:113`).
- Task:
  1. Reproduce it: loop the full Legacy selection under load at 6 test threads, with the fixture's failure path printing the connection and admission state (test-only diagnostics), until it fails or 60 loops pass. Then the same at 3 threads.
  2. Find the cause: which holder keeps the credential connection taken at that moment (a previous vault dropped on a detached exchange thread, a lease, the admission, an observer), and why the bounded wait does not cover it.
  3. Fix it in the fixtures or test seams so a test never opens a vault while a previous holder of the same store's connection is alive. If the cause is a product defect, fix the product minimally within C10 and the V1 lens, and state it plainly.
  4. Prove it: 60 consecutive clean full Legacy runs at 6 threads and 20 at 3 threads; Collector 5 times; and V1 43, C5 4, E/K/S/M 74, Fleet API 29, Fleet 19, State 122, Stream 164, storage (only the 3 V2 failures) and the ledger 190/190.
- Record the cause and fix under `review_finding_dispositions` as `DEC-050.3` with file:line, and the loop counts under `repeat_runs`.
- Stop rule: if there is no reproduction in 60 plus 60 loops, stop and report the method, counts and any diagnostics seen. Make no speculative change.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T02

## RESULT M01-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
