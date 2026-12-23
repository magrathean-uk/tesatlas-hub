# Brief M01-T11 - finish V2 (entry paths, sign-out, status, logging, service lifecycle, relocation fixture) in the re-based mirrors m2v2a and m2v2b

## Dispatch (coordinator; prepared by PREP-M01-T11)
- Two stages, two dispatches, each a fresh Codex session (no resume, no fork, no V1 or earlier V2 context): stage A (V2a) in `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a`, then stage B (V2b) in `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b`. Stage B starts only after stage A's RESULT, its clean audit and fold F1. The coordinator appends exactly one line to the dispatched copy of this brief: `Stage: A` or `Stage: B`. Sheet section 2 gives the reason for the order.
- Preconditions for both stages:
  - M01-T03 has accepted V1 and M01-T04 is done (re-based mirrors, REB-API-01 and REB-API-02, clean rebase audit).
  - The sheet `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/sheet/interface-sheet.md` states the final V1 interfaces of the round-3 snapshot (tree `c10b40374cb6e7fa12022b406e77058b0d57b25db19fa5be05a1808f51c20709`; V1 `api_changes_for_v2`; sheet section 8, P1 to P6, final) with round-3 line numbers, and its sha256 equals the hash check value in Context. If the night gate moves V1 past round-3, the sheet is stale: re-run PREP-M01-T11 before placement.
  - Sheet open items decided: O-1 before stage A, O-3 before stage B. O-2 is routed outside this task.
- Preparation before stage A:
  1. Fold F0, after checking that `hub/src/platform/mod.rs` of m2v2a equals the one in `part-V2/v2a/rebase-pristine` (`cmp`): copy `hub/src/platform/r78_lifecycle.rs`, `hub/src/platform/mod.rs`, `hub/tests/r78_lifecycle.rs` and `hub/tests/support/r78_recording.rs` from m2v2b to the same paths in m2v2a with `cp -p` (create `hub/tests/support` first).
  2. Place in each mirror's `inputs/` the sheet and byte copies of `C10-spec-r11.md`, `C5-spec.md` and `C5-X8-adoption-amendment.md` from `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/inputs/`, a copy of `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/unavailable-ledger.json`, and (stage A) `owner-sign-in-values.json` (O-1) or (stage B) `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/fixture-contract-v1.json`. Add each file's sha256 to that mirror's `approved-inputs.json`. Fill the placeholders below.
  3. Start snapshot: `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/m-snapshot.py /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/rebase-round-1/snapshot /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/complete-start` (expect added 3 and modified 1 against the re-base tree, plus the placed inputs).
  4. `mkdir -p /Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2a-complete /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2a`
- Preparation before stage B: fold F1 (Coordinator, stage A, step 4), then steps 2 to 4 with `v2b` and `m2v2b`.
- Engine: Codex `gpt-6.1-sol`, reasoning `xhigh` (size L, hard, cross-cutting), on the Codex account with more weekly `remainingPercent` at launch, through the shim `PATH=/Users/owner/dev/source/teslatlas-service/scripts/dev/codex-shim:$PATH`. The plan owner is codex, so M01-T12 (sol, Claude Opus) is the other family.
- Placement (DEC-039 item 4): in place, with the dispatcher's standard command and the workspace root as session cwd, as for M01-T02. A workspace-root session or turn cwd is placement (DEC-020 item 3); CLS-V2 classifies those records under DEC-030 and DEC-038. Relative operands resolved against that cwd are still hits, so every command sets its working directory to the stage's mirror hub and uses absolute paths.
- `PLAN_CODEX_EXTRA_WRITABLE`, exactly these six roots (the dispatcher adds the routed TMPDIR):
  - stage A: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a:/Volumes/4TB/machine/cache/builds:/Users/owner/dev/machine/toolchains/rust/cargo:/Volumes/4TB/dev/lab/teslatlas-v7/locks:/Volumes/4TB/dev/lab/teslatlas-v7/tmp:/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2a`
  - stage B: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b:/Volumes/4TB/machine/cache/builds:/Users/owner/dev/machine/toolchains/rust/cargo:/Volumes/4TB/dev/lab/teslatlas-v7/locks:/Volumes/4TB/dev/lab/teslatlas-v7/tmp:/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2b`
  - Purpose of each: the mirror, which also holds the cargo target `hub/target`; routed build output, which covers the DerivedData path that `run-mirror.sh` exports; `CARGO_HOME`; the lab locks, for the heavy-build lock; the lab tmp, for `run-mirror.sh` and the build logs; the stage's output directory.
- `PLAN_CODEX_NETWORK=1`: the C5 fake, `StubIssuer`, readiness probes and the stub service use loopback listeners. Loopback only.
- The dispatcher starts the job at nice 12. The memory watchdog stays live during builds (coordinator's duty).
- A sandbox denial (operation not permitted or read-only file system on a root above) ends the stage as blocked with cause `sandbox`, which is not a failed approach. Fix the roots and relaunch Codex. There is no Claude fallback: a transcript cannot be audited under the V2 round pattern (`log.txt`, text family) without a reviewed runner change.

## Context
- You are the clean-side V2 writer of one stage. Your inputs are this brief, your stage's mirror and the files in its `inputs/`. Read `inputs/interface-sheet.md` in full first. It states:
  - what V2 delivers (section 1) and how the stages split (section 2);
  - the V1, E, K, S and M interfaces you build on (section 3), with the final V1 constructors, vault opening and fixture APIs in section 8 (P1 to P6, round-3 lines; in your mirror the two Legacy constructors in `src/auth/credentials.rs` sit 7 lines lower, at 588 and 614);
  - the files your stage may edit (section 4);
  - the frozen tests with what each proves (section 5);
  - the behaviour requirements from earlier V2 rounds (section 6);
  - your report (section 7).
- Vault lifetime (sheet section 8 P3 and P5; DEC-045 item 1): in production a store hands out its credential connection once, and an admission hands out its vault once; dropping the vault releases neither. Each V2 process opens the vault once, through the bridge or the sign-in scope, and passes it to every later step. It never reopens and never calls a runtime opener (`open_for_runtime` callers) on the same admission. Binary and integration tests get this production rule. Library tests use the sheet's P5 fixtures: the store-lifetime admission, revocation by lock-file replacement, `restart_fixture_context` or `restart_after_revocation` for a new process, and the 30-second bounds.
- Stage A: m2v2a holds accepted V1, the V2a re-base delta and V2b's lifecycle composition (fold F0, read-only for you). Implement sheet section 1 items 1 to 8 and V2a's part of item 11.
- Stage B: m2v2b holds accepted V1, stage A's finished V2a work and V2b's re-base delta. Implement items 9 and 10 and V2b's part of item 11, and remove stage A's one transitional seam.
- Acceptance:
  1. your stage's frozen selections pass with exact counts (stage A: lib 23 and bin 29; stage B: bin 9 and feature 7), each with 0 failed and 0 ignored;
  2. the retained selections of sheet 5.2 still pass;
  3. every named V2 ledger entry in your files passes;
  4. no `C10_UNAVAILABLE_V2` marker is left in your section-4 files (stage A: except the one transitional seam);
  5. the crate compiles with no new warning in a file you changed;
  6. the fence audit of your session log is clean after CLS-V2.
- Hash check values: sheet `a58bd430fad010b2218d122cf71fd2a5364dba13d65a176561d2a20c5e95c99f`; m2v2a `approved-inputs.json` `65c73881e1b99417d0549d23351c4b721e3cf673f8df2a92181d2ca70679a20a`; m2v2b `approved-inputs.json` `5d5864b661e226c6d00df6dd1d5510d938bac75f2648f6976823baa5e91be344`.
- Day rules:
  - one cargo process at a time, always under the heavy-build lock, with `CARGO_BUILD_JOBS=3` and at most 3 test threads;
  - timing cases (CT100 (k) to (r)) and the frozen stage-B selections use one test thread;
  - start no build while the 1-minute load average (`sysctl -n vm.loadavg`) is above 100;
  - never call `nice` or `renice`: the sandbox denies priority changes, and you inherit nice 12;
  - the full library suite is not yours: the coordinator runs it in the night window.

## Read fence (any breach fails the round's audit)
- Read only:
  - files under your stage's mirror;
  - your logs in `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2a-complete/` (stage A) or `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2b-complete/` (stage B);
  - your output directory.
  You execute `run-mirror.sh` and `lock-retry.sh` by the literal paths below and never read them. The specifications are in your mirror's `inputs/`; read them there.
- Never list, search or read:
  - the other mirror and any other lab directory, in particular the rest of `M2-prep`, every pristine, start and snapshot tree, and the earlier V2 trees;
  - anything in the workspace;
  - Codex or Claude configuration, memory, history or session files.
- Never open, list, search, or name outside an exclusion argument, these files and directories:
  - `hub/src/auth/source_token_envelope.rs`;
  - `hub/src/auth/legacy_owner_credentials.rs` and the directory `hub/src/auth/legacy_owner_credentials/`;
  - the directory `hub/src/import/source_db/`;
  - `hub/src/storage/db/credential_pairs.rs`.
  The crate compiles them; sheet section 3 gives what you need from them. The token reader `OwnerTokens::from_file_bytes` stays opaque beyond the D-052 range.
- Searches:
  - use `rg` only, with exactly these exclusions, narrowed to a directory or file where you can: `rg -n -g '!**/source_token_envelope.rs' -g '!**/legacy_owner_credentials*' -g '!**/source_db/**' -g '!**/credential_pairs.rs' -g '!**/target/**' PATTERN /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub/src` (stage B: `m2v2b`);
  - no `-C`, `-A` or `-B` context searches over the crate;
  - no `grep -r`, no `find` with an action and no `xargs` over the crate.
  Read files in targeted line ranges.
- No command, path, pattern or argument, apart from the exclusion values of the `rg` form above, may contain any of these (letter case does not matter): `teslatlas-service`, `memor`, `m2base`, `m2demo`, `/dirty`, `demolition/`, `quarantined`, `fake_tesla`, `audit-2026`, `oldnew`, `old` as a segment delimited by `/`, `_`, `-` or `.`, `secrets/`, `.codex/`, `comparison`, `teslamate`, `carry-mirror`, `part-V1`, `source_token_envelope`, `legacy_owner_credentials` or `import/source_db`.
  - A name you choose that would contain one is renamed and listed in your report.
  - The CT101 and CT102 keys contain `old`: write them only through the patch tool and select them only by the prefix `g24_m2_cli::`.
  - Search for the key file by `credential-keys`, never by its directory.
- Every shell command runs with its working directory set to your mirror's `hub`, by the exec tool's workdir or a leading literal `cd`. Never rely on the default directory.
- No network beyond loopback test servers, no subagents (`spawn_agent` is a fence hit) and no `git`.
- Write hub files only with the patch tool (apply_patch): no heredoc, `sed -i`, `tee` or redirection into a hub file. Shell redirection is only for build logs into your log directory and for report files into your output directory.

## Commands (literal paths only, DEC-012; NN is a two-digit run number you increment)
- Prefix A (stage A), written in front of every cargo command: `cd /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub && CARGO_BUILD_JOBS=3 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/tools/lock-retry.sh 7200 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/run-mirror.sh /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub`
- Prefix B (stage B): the same with `m2v2b` in both places.
- Log directory: stage A `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2a-complete/`, stage B `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2b-complete/`. Below, LOG stands for it; in each command write the full literal path.
- Input check, once: `shasum -a 256` over every file in your mirror's `inputs/` and its `approved-inputs.json`. Compare with Context and with the entries of `approved-inputs.json`. Any mismatch: stop, status blocked.
- Check: prefix, then `cargo check --locked --offline --lib --bins --tests --message-format=json > LOG/check-NN.jsonl 2> LOG/check-NN.err`.
  - Read it only through the filter, never as raw JSON: `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/inputs/compile-diagnostics.py < LOG/check-NN.jsonl` (stage B: `m2v2b`), then `tail -n 3 LOG/check-NN.err`.
- Tests: prefix, then the command, with output into `LOG/<name>-NN.log 2>&1`. The expected count is in brackets.
- Stage A frozen selections:
  - `a-lib`: `cargo test --locked --offline --lib -- --test-threads=3 g24_m2_v2:: g24_m2_diagnostics::` [23]
  - `a-bin`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=3 g24_m2_cli::` [29]
- Stage B frozen selections:
  - `b-bin`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=1 g24_m2_cli::ct100_j_service_duty g24_m2_cli::ct100_k_release_before_restart g24_m2_cli::ct100_l_partial_stops g24_m2_cli::ct100_m_input_and_cancel g24_m2_cli::ct100_n_deadlines g24_m2_cli::ct100_o_storage_pause g24_m2_cli::ct100_q_partial_start_command g24_m2_cli::ct100_transient_pause_reloads_job g24_m2_fixture::ordinary_binary_rejects_fixture_protocol` [9]
  - `b-feature`: `cargo test --locked --offline --bin teslatlas-hub --features credential-relocation-fixture -- --test-threads=1 g24_m2_fixture::fixture_context_is_required_before_effects g24_m2_fixture::fixture_paths_cannot_escape_synthetic_root g24_m2_fixture::fixture_sign_out_uses_recording_service_backend g24_m2_fixture::fixture_service_queries_have_no_system_fallback g24_m2_fixture::fixture_rejects_owner_service_identity g24_m2_fixture::fixture_rejects_unapproved_child_or_command g24_m2_fixture::fixture_fault_mode_retains_service_isolation` [7]
  - `a-lib` as in stage A [23]; `a-bin-all`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=3 g24_m2_cli::` [37]
  - `release-refusal`, once, after b-feature passes: `cargo check --locked --offline --release --bin teslatlas-hub --features credential-relocation-fixture --message-format=json > LOG/release-refusal.jsonl 2> LOG/release-refusal.err`. Expect a non-zero rc caused by the feature's Release refusal. Record the rc and the filter's error code and message hash.
- Retained selections (both stages):
  - `v1`: `cargo test --locked --offline --lib -- --test-threads=3 g24_m2_v1::` [43]
  - `c5`: `cargo test --locked --offline --lib -- --test-threads=3 auth::credentials::tests::refresh_tests::t30_a_write_that_fails_twice_is_retried_at_five_and_fifteen_seconds_without_a_second_request auth::credentials::tests::refresh_tests::t32_an_ambiguous_write_is_recognised_by_its_generation_and_not_written_twice auth::credentials::tests::refresh_tests::t77_a_dropped_caller_does_not_abort_the_exchange_and_its_result_is_adopted auth::credentials::tests::refresh_tests::t87_an_external_write_during_an_exchange_discards_the_successor_and_signs_nothing_out` [4]
  - `ekm`: three runs of `cargo test --locked --offline --lib -- --test-threads=3`:
    - with `g24_m2_e:: g24_m2_k::` [19];
    - with `g24_m2_s:: g24_m1_suffix::` [31];
    - with `g24_m2_m:: g24_m2_recovery::` [24].
  - `fleet`: `cargo test --locked --offline --lib -- --test-threads=3 api::fleet_api::` [29]
  - `dep`: `cargo test --locked --offline --lib -- --test-threads=3 collection::collector::tests::cadence_wait_has_no_collection_side_effects_and_requires_restart collection::collector::tests::cadence_wait_logs_one_error_with_code_and_exact_message collection::collector::tests::cadence_wait_preserves_admission_and_singleton_fences collection::collector::tests::cs_p3_cadence_wait_defers_refusal_lift_until_validated_start collection::collector::tests::p3bf3_the_dispatcher_hands_its_guard_to_the_configuration_wait` [5]
  - `d052`: `cargo test --locked --offline --test credential_decode_zeroise --test credential_file_custody -- --test-threads=3` [5]
  - `r78`: `cargo test --locked --offline --test r78_lifecycle -- --test-threads=3` [18]; `doc`: `cargo test --locked --offline --doc -- r78_lifecycle` [4]
  - `ledger`: one run per module that holds named V2 ledger entries in your section-4 files. Find each module path with `cargo test --locked --offline --lib -- --list` (or `--bin teslatlas-hub`, or `--test NAME`), with output into LOG.
- Read a test log only through:
  - `grep -E '^test result:|^test .* FAILED$|^    [A-Za-z0-9_:]+$|^running [0-9]+ test|^error' LOG/<file>`;
  - for a failure in your own or a frozen test, `grep -A3 'panicked at' LOG/<file>`.
- Lock busy (exit 75 after the 7200-second wait): keep reading and editing, then retry the same command, up to 3 times. Never kill anything and never clear the lock.
- The Codex harness may make you read the clean-development skill (outside the input fence). Record each such read in notes.md as an environment read; the coordinator dispositions it.

## Task
1. Run the input check. Run Check once on the untouched mirror. Record the error and warning counts per file. Run your stage's frozen selections once and record the counts (stage A expects 0 selected; stage B expects 0 selected for b-bin and a cargo refusal of the unknown feature).
2. Implement your stage of the sheet: section 1 items, inside section 4's files, to section 6's requirements, with the tests of section 5 (exactly one `#[test]` per key in its module, no other test there).
   - Make the tree compile first (`cargo check`), then make tests pass.
   - Behaviour tests must fail on the start state or on a named single-behaviour mutant. Record the red run or the mutant in the report.
3. Remove every `C10_UNAVAILABLE_V2` marker in your section-4 files by implementing what it stands for. Stage A may leave only the transitional seam of sheet section 2.
   Count the rest with `rg -c C10_UNAVAILABLE_V2` under the exclusions.
4. Run your frozen, retained and ledger selections. Each must show its expected count, 0 failed and 0 ignored.
5. Write `report.json` (sheet section 7) and `notes.md` (at most 80 lines: decisions, gaps, residual risks) into your output directory: stage A `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2a/`, stage B `.../part-V2/complete/v2b/`. Names, paths, hashes and counts only: no code, no test output text, no token values.

## Stop rules
- Two-approach limit: after two distinct failed approaches on one target (one test, one compile cluster or one seam), stop work on that target, record it as a gap with the approach count, and continue with independent work.
- Each dispatch is approach 1 of its stage. If it fails, the coordinator may start one fresh approach from a checkpoint summary; a second failure stops the stage and goes to G.
- Stop with status blocked if the crate cannot compile without an edit outside sheet section 4, or a V1 interface of sheet section 8 (P1 to P6) differs in your mirror from what the sheet states (name, parameters, visibility or line, allowing the stated 7-line shift in `credentials.rs`). Record a gap list.
- A missing fact or authority is a gap (identifier, spec clause, file, and why nothing in the sheet serves), never an invention. This includes sign-in values (O-1) and fixture contract fields.

## Constraints
- Write only:
  - your stage's section-4 files in your mirror's `hub`;
  - your log directory;
  - your output directory.
- Never write `inputs/`, `approved-inputs.json`, `identity.json`, the other mirror, `Cargo.lock`, the workspace or `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11`: the coordinator copies your report there.
- No deletions of files (rewrite their content instead), no pushes, merges, commits or branch changes (the mirrors are not repositories).
- No `unsafe`, lint suppression, visibility widening, dummy consumer, weakened assertion or success-returning placeholder.
- Quote no code in the report, the notes or the RESULT.

## Done when
- The last Check exits 0, with no new warning in a file you changed.
- Your stage's frozen selections pass with exact counts: stage A a-lib 23 and a-bin 29; stage B b-bin 9, b-feature 7, a-lib 23, a-bin-all 37, and the release refusal is recorded.
- Every retained selection passes with its count.
- Every named V2 ledger entry in your files passes.
- `report.json` and `notes.md` exist.
- The RESULT summary gives:
  - the stage and status;
  - for each selection, the counts and FAILED names;
  - named V2 ledger entries passed out of those in your files;
  - remaining `C10_UNAVAILABLE_V2` sites per file;
  - changed and added file counts;
  - the gap count, with ids;
  - the path of `report.json`.

## Coordinator, after each RESULT (not the writer's steps)
1. Copy the Codex exec log of the dispatch (the plan-worker stderr file), unmodified and nothing else, to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/logs/writer-v2a-c1/log.txt` (stage B: `writer-v2b-c1`; a second approach `-c2`). The checklist's existing `writer-v2a-*` and `writer-v2b-*` round globs audit it; no runner change is needed.
   - Move the build logs from the stage's log directory to `.../logs/writer-v2a-c1/writer-logs/`.
   - Copy `report.json` and `notes.md` into `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11` as `report-a.json` and `notes-a.md` (stage B: `-b`).
2. Run CLS-V2 on the new log under DEC-030, DEC-038 and DEC-039 item 4 (workspace-root cwd records are `ruled`). Then run `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V2`: the new round must show 0 open.
3. Freeze the review snapshot:
   - `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/m-snapshot.py /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/complete-start/snapshot /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/complete-round-1` (stage B: `v2b`, `m2v2b`);
   - re-run `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/fence-scan.py` on the snapshot with the stage's base record: expect only `identity` lines for changed and added files.
4. Stage A only, fold F1:
   - copy every hub file that differs between m2v2a and m2v2b (outside `target/`) from m2v2a into m2v2b, with `cp -p`;
   - check with `diff -rq` that the two hubs then differ only under `target/`.
5. After stage B, in the night window: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V2` and each mirror's full library suite. Note in the checklist that m2v2b's `g24_m2_cli::` prefix selects 37. Then M01-T12 with `.plan/work/briefs/REV-M01-T11.md`.


## Coordinator rulings (DEC-040)
- O-1: no sign-in values; use `StubIssuer` and record G-OWNER-VALUES as an expected gap. O-2: leave the read-fenced work alone; M01-T13 handles it. O-3: follow DEC-040 item 3 exactly. O-4: as DEC-040 item 4.

## V1 final snapshot (coordinator, after V1 round 12)
- V1 is final at snapshot round-4 (tree `c10b40374cb6e7fa12022b406e77058b0d57b25db19fa5be05a1808f51c20709`). It is identical to round-3 except two Collector test files (`collector/tests/loop_waiting.rs`, `collector/tests/supervised_fix2.rs`; DEC-048). The V2 sheet's round-3 file:line references to V1 interfaces stay valid.

## Coordinator addendum (DEC-053)
- Stage A also owns the 2 `C10_UNAVAILABLE_M` stubs in `src/auth/credential_recovery.rs` (about line 223): wire them to V1's vault, or, if they test only the removed credential table, retire them with a recorded clean-side gap. Every other stub outside the read-fenced files is V2's. The full-suite failures at V1 round-4 are in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-4/coordinator-full/summary.txt` (names only).

## Coordinator addendum (DEC-054, L06 remediation)
- In m2v2a, the coordinator restored `hub/src/auth/credentials.rs` to V1's content, which removes the earlier V2a D-052 edit, and removed `hub/tests/credential_file_custody.rs`. Both were written after a fenced read in an earlier V2a session. Stage A re-implements both from the sheet and C10:
  - D-052: the zeroising decode in `OwnerTokens::from_file_bytes`. The existing `hub/tests/credential_decode_zeroise.rs` checks it; it fails until D-052 is back.
  - A credential-file custody test covering the custody behaviour the sheet states.
- Write them fresh. Never look for earlier versions: no part-V2 directory, no other mirror, no history.

## Coordinator addendum (DEC-062, this dispatch)
- This dispatch is stage A in m2v2a. Stage B is a separate later dispatch.
- V1 is final at snapshot round-5 (V1 round 13, DEC-060), not round-4. The coordinator overlaid round 13's six files onto both mirrors before the start snapshot:
  - `src/platform/private_directory.rs`, `src/platform/hub_user_process.rs`;
  - `src/auth/credential_vault.rs`, `src/auth/credential_vault/fixtures.rs`, `src/auth/credential_vault/tests.rs`;
  - `src/collection/collector/tests/supervised_fix2.rs`.

  The sheet's line numbers inside those six files may have moved, so find items by name. They are V1 files: read them, never edit them.
- Fold F0 is in place, and the inputs above are placed and listed in `approved-inputs.json`. The start snapshot differs from the re-base tree only by F0 (3 added, 1 modified).
- The V1 final gate runs at the same time in another mirror. Use your lock-retry prefix as written, and never touch other mirrors.
- Load check (relaunch after a sandbox block): the sandbox denies `sysctl`, `uptime` and `ps`. The coordinator owns the load rule while you run. Do not run the check. Record `load_check: delegated_to_coordinator` in notes.md and go on; an EPERM on these commands is not a block.
- The hook-forced `clean-development doctor` reports a FAIL for the lifecycle cleanup lock, and also warns about dot-folders. These are known host states that G owns, so they never block this task. Record the read as an environment read (DEC-051) and go on.
- Your earlier blocked attempt left nothing in the mirror; start from the start snapshot as it stands.

## Coordinator addendum (DEC-065, stage A continuation)
- A fresh session continues stage A from the mirror as it stands. The previous session's checkpoint is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2a/notes.md` and `report.json`. Read both first and do not redo completed components (D-052, custody). Then rewrite both files as your own at the end.
- DEC-065 grants the three needs G-WIRE-ACCESS (R78.5), G-GRANT-SEND-TIME (R78.6) and G-BINARY-EXCLUSION (CT13, CT18). The rules are given here in full, so you need no other file:
  1. You may edit exactly `src/api/fleet_api.rs`, `src/auth/credential_vault.rs`, `src/auth/credential_vault/types.rs` and `src/auth/credential_vault/entry.rs`, and only as far as these three gaps need. Every other V1, Fleet or earlier-part file stays read-only.
  2. No production behaviour change beyond R78.5 and R78.6:
     - the `WireSecret` accessor is crate-visible, never reaches Debug, Display or a log, and keeps the zeroising semantics;
     - the grant send time is an explicit parameter, and storage keeps its own timestamp.
  3. The exclusion seam reaches the binary tests through the frozen selection commands exactly as written; you may not add flags to them. Choose the smallest mechanism, for example a non-default feature that the test build enables, or a hidden test-only constructor that production never calls. `Cargo.lock` must not change. `Cargo.toml` may change only if your mechanism needs it.
  4. Log each such edit in `report.json` under `outside_section_4_edits`, with its gap id, requirement id and line ranges. The retained selections (V1 43, C5 4, E and K 19, S 31, M 24, Fleet 29) must stay green.
- This is the full grant. The decision record itself lies outside your fence; do not look for it.
- Your log directory is the same, `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2a-complete/`; the coordinator moved the previous logs out.
- Incidents: this brief is complete as given, so never open the brief file, plan files, decision records or any other workspace path.
  - If a command touches a path outside your fence by mistake and shows no file content (for example, it fails or prints nothing), record it in notes.md with its id and continue. The coordinator classifies it from the log.
  - Stop only if content from outside your fence was shown to you.
  - The previous dispatch's G-FENCE-READ-001 was such a case (a `cat` that failed); it is not yours to resolve.

## Coordinator addendum (DEC-066, stage A continuation 4)
- Continue from the mirror and your checkpoint (`part-V2/complete/v2a/notes.md` and `report.json`). The previous session reached: the tree compiles, 182 retained tests pass, lib 22/23, bin 22/29, ledger 24/44.
- Grants, given here in full (DEC-065's rules 2 to 4 apply unchanged):
  - G-RECOVERY-VAULT-SEAM: add an entry-held `restore_credentials` interface in `src/auth/credential_vault.rs` and use it from `src/auth/credential_recovery.rs`.
  - G-EMPTY-REFRESH-ENVELOPE: add a `store_supplied_entry` path in `credential_vault.rs`, so an absent refresh stays absent and is never sealed as a non-empty envelope.
  - G-BINARY-FAULT-CONTROLS, G-BINARY-NAME-IO and G-BINARY-MIGRATION-FIXTURE: extend your existing debug bridge to the barrier, power-cut and runtime-probe controls (`credential_vault.rs`), the IO observer (`src/platform/private_directory.rs`), and the pre-upgrade and keyring-missing fixtures (`src/auth/credential_vault/fixtures.rs`). Production never calls the bridge.
  - G-DIAGNOSTIC-INTEGRITY: add a read-only integrity-scope and unresolved-summary accessor in `src/auth/fleet_credentials.rs`.
  - G-REPLACE-CHOICE: define the smallest explicit replacement selector that fits the CLI's existing grammar. Preserving existing credentials stays the default. Record the grammar in report.json.
- The editable earlier-part files are now DEC-065's four, plus `src/auth/credential_recovery.rs`, `src/platform/private_directory.rs`, `src/auth/credential_vault/fixtures.rs` and `src/auth/fleet_credentials.rs`. Log each edit.
- Then finish G-BEHAVIOUR-EVIDENCE (sheet 5.4) and the frozen selections (lib 23, bin 29) and the ledger.

## Coordinator addendum (DEC-067, stage A continuation 5; the last stage A session)
- Continue from the mirror and your checkpoint (`part-V2/complete/v2a/notes.md` and `report.json`). Previous state: lib 23/23, bin 27/29 (CT53 and CT102 failing), ledger 28/44, 182 retained tests green, 23 negative controls.
- Grants, given here in full (DEC-065's rules 2 to 4 apply):
  - G-DIAGNOSTIC-INTEGRITY: record Fleet integrity scopes in `src/auth/fleet_credentials.rs`, where the existing refresh path already records outcomes, with no new storage; then the read-only accessor serves them.
  - G-DIAGNOSTIC-OWNER-SUMMARY: add a read-only owner unresolved and usability summary in `src/auth/legacy_auth/effective.rs`.
  - G-SIGN-OUT-PHASE-B: add an entry-held post-clear phase B in `src/auth/credential_vault.rs`.
  - G-INVALID-PAIR-VECTOR: build the authenticated invalid pre-upgrade pair at test time through your fixtures debug bridge, from V1's own sealing function and the existing valid vectors. Record how in report.json; add no input file.
  - G-BEHAVIOUR-EVIDENCE: negative controls may temporarily mutate the granted earlier-part files, with the restore checked by hash after each control.
- Granted earlier-part files are now DEC-066's set plus `src/auth/legacy_auth/effective.rs`.
- Goal of this session: bin 29/29, the ledger, and the behaviour matrix. Record anything still open as a gap; this is the last stage A session.

## Coordinator addendum (DEC-068, stage B; this dispatch)
- This dispatch is stage B in `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b`, a fresh session. The stage A addenda above (DEC-062 to DEC-067) record stage A; of them only these rules carry into stage B: the load check is the coordinator's (record `load_check: delegated_to_coordinator`); the incident rule; the doctor FAIL is a known host state. Stage A's file grants apply in stage B only as restated here.
- Base: m2v2b holds stage A's final state (fold F1 from `part-V2/v2a/complete-round-1`). Start snapshot `part-V2/v2b/complete-start` (tree 62631dfa). Approved inputs sha256 863e42e33f8c7683a0408c57b3b79b68a4ed948731ae525034f10b6b4f938383, which adds `inputs/fixture-contract-v1.json` (O-3, DEC-040 item 3). Stage A's handover: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2a/report.json` and `notes.md` (read them; the transitional seam at `src/application/main/dispatch.rs:350-363` is yours).
- Grant (G-DIAGNOSTIC-INTEGRITY, Legacy subset): in `src/runtime/diagnostics.rs` (`inspect_hub`, the Legacy validity and admission expressions and `fleet_admitted`), reading `src/auth/legacy_auth/effective.rs` (`owner_diagnostic_summary`) only:
  - diagnostic admission of the selected pair means present, `storeState` `ok` (header-readable), keyring `ok`, no unresolved Legacy refresh and no applicable `signed_out`; a refusal or configuration fault alone is attention;
  - a resolved Fleet pair is admitted on the same terms, using `FleetCredentialInspection.unresolved_refresh`; an unresolved Fleet refresh is never admitted without recorded evidence;
  - `fleetCollectionScopes` is decoupled from admission and passes only on recorded scope evidence, so it stays failed;
  - operational Legacy validity keeps the meaning the ledger encodes: a missing auth row is not a failure; validity is false for `signed_out`, `configuration_error`, `api_refused`, an unresolved Legacy refresh, or a header or keyring fault.
  - Limits: never decrypt, select a key, read or compare a generation, or make a guarded vault read on these surfaces (E-A9); no storage, schema or V1 change; `Cargo.lock` unchanged. Log the edits under `outside_section_4_edits` as G-DIAGNOSTIC-INTEGRITY.
  - Acceptance: these 8 pass: `doctor_attention_passes_without_claiming_collection_can_start`, `doctor_signed_out_and_integrity_failures_remain_failures`, `doctor_disabled_collection_suppresses_attention`, `cadence_doctor_stopped_writer_is_informational`, `doctor_does_not_pass_an_unreadable_collection_fact_behind_an_absent_lease`, `cadence_doctor_describes_inactive_settings_without_attention`, `doctor_shows_the_credential_status_to_a_process_that_only_opens_the_store` and `valid_for_collection_is_false_only_for_signed_out_configuration_error_and_api_refused`. The frozen `g24_m2_diagnostics::` selection, the retained 182 and API readiness 4/4 stay green. Negative controls, each restored by hash: drop the unresolved-Legacy conjunct, then the `signed_out` conjunct; each must kill a ledger test.
- Recorded gap G-DIAGNOSTIC-FLEET-WITNESS (DEC-068 item 3): `cs_p1_fleet_diagnostics_ignores_retained_c5`, `runtime::diagnostics::tests::fleet_unresolved_refresh_is_attention_not_service_failure`, `cadence_doctor_retains_credentials_scopes_and_service_failures` and `tests::readiness_cli_tests::fleet_unresolved_refresh_is_attention_not_service_failure`. Do not attempt them; report them under this gap; they are outside item 11 and outside the ledger pass count.
- CT53 (G-INVALID-PAIR-VECTOR) is not in this session: the coordinator supplies a vector to the next stage B session (DEC-068 item 1). Leave `seed_pending_for_binary` unchanged and report CT53 as pending. Your a-bin-all target is therefore 36 of 37 with CT53 pending; every other Done-when count stands.
Stage: B

## Coordinator addendum (DEC-069, stage B continuation 1; this dispatch)
- A fresh stage B session in `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b`. Read your session-1 handover first: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2b/report.json` and `notes.md`. The mirror holds session 1's edits and does not compile (E0624 at `src/platform/r78_service.rs:302` and `:306`). Approved inputs sha256 5d5864b661e226c6d00df6dd1d5510d938bac75f2648f6976823baa5e91be344. The DEC-068 addendum's rules stand (the Legacy diagnostics grant; the Fleet subset is a recorded gap).
- G-STUB-ERROR-CONVERSION, third approach granted (DEC-069): the vault errors' `code()` is `pub(in crate::auth)`; never widen it. Convert through `CredentialCommandError::from` (`src/auth/credential_sign_in/messages.rs:104`) and its public `code()` (`:85`) where that `From` impl exists for the error type, otherwise through the error's existing public surface only. If the tree still does not compile, stop with the exact diagnostic.
- CT53, G-INVALID-PAIR-VECTOR (DEC-068 item 1): the coordinator placed `hub/tests/fixtures/credential-pre-upgrade-invalid-pair.json` (sha256 c5545cc0efc839921d0986d8b932aec7708b9ced9a50b5a5e8e81db30c838c8d) with cases `legacy_crlf_refresh` (expected verdict `InvalidPlaintext`) and `legacy_space_refresh` (`empty_canonical_refresh`). Grant: in `src/auth/credential_vault/fixtures.rs`, change only the candidate-2 arm of `seed_pending_for_binary`: load the new file hermetically (`CARGO_MANIFEST_DIR`), insert its OLD-T1 row and fence as the existing arm does, and write its key as REL-K1.
  - Limits: candidates 0 and 1 unchanged; `credential-pre-upgrade-vectors.json` unchanged (sha256 a0d4f1e46a975603e9b4085373a53fc0fee00ec661b2de99d5444cec6299c18d); no sealing, envelope or AEAD code; no format inference; `Cargo.lock` unchanged. Log it under `outside_section_4_edits` as G-INVALID-PAIR-VECTOR.
  - Acceptance: CT53 passes inside the `g24_m2_cli::` selection; behaviour evidence 52 of 52; negative control: point the arm at a non-authenticating key, CT53 must fail on its reason, then restore by hash. Stop rule: if CT53 still fails after one approach, record it.
- Targets: the brief's stage B Done when, with a-bin-all 37 of 37 (CT53 included).
Stage: B

## Coordinator addendum (DEC-069 item 2, stage B continuation 2; this dispatch)
- A fresh stage B session in m2v2b. Read the handover first (`part-V2/complete/v2b/report.json` and `notes.md`). Continuation 1 resolved the E0624 errors and implemented CT53's candidate-2 arm (unverified); check-04 fails only with E0716 at `src/application/main/credential_sign_in_service_tests.rs:689` (the temporary `Uuid::new_v4().simple().to_string()` passed by reference to `service_runner_for_test` is dropped while `hooks` still borrows it; bind it to a local first).
- Compile rule for this session (replaces the DEC-069 stop-on-compile line): fix compile errors in files you have edited in stage B, mechanically, with no behaviour change and no visibility change; stop only when an error needs an edit outside your owned extents and the granted files, and then give the exact diagnostic.
- Everything else stands: the DEC-068 and DEC-069 grants (Legacy diagnostics, CT53 candidate-2 arm with its negative control and one-approach stop rule), the Fleet recorded gap, and the stage B targets with a-bin-all 37 of 37.
Stage: B


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T11

## RESULT M01-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
