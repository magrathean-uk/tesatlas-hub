# Brief M01-T04 - re-base V2a and V2b on accepted V1 in the rebuilt mirrors m2v2a and m2v2b

## Dispatch (coordinator; prepared by PREP-M01-T04)
- Preconditions: M01-T03 has accepted V1, and phase 2 of `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T04/analysis.md` (section 4) has run: the receipt `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase-build-receipt.json` exists, both fence scans match, and both start snapshots exist. Fill the four hash placeholders below from that receipt (`parts.<part>.identity_sha256` and `approved_inputs_sha256`). Phase 2 is pinned to the final V1 snapshot `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-4/snapshot` (tree `c10b40374cb6e7fa12022b406e77058b0d57b25db19fa5be05a1808f51c20709`), and every line number in Context is from that tree (PREP-M01-T04 analysis, section "Round 2"). If V1 moves past round-3, `phase2-build.py` exits 3: re-run the PREP-M01-T04 tools and update Context before dispatch.
- Engine: Codex `gpt-6.1-sol`, reasoning `high` (size M; mostly verification with at most small edits), on the Codex account with more weekly `remainingPercent` at launch, through the shim: `PATH=/Users/owner/dev/source/teslatlas-service/scripts/dev/codex-shim:$PATH`. A fresh session: no resume, no fork, no V1 or earlier V2 context. The M01-T04 review is then Claude Opus (other family).
- Session cwd and Codex `-C`: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a`, not the workspace. This round is audited as an exec text log (`part-V2/logs/rebase-*/log.txt`), whose pattern family names the workspace path, and V2 has no workspace disposition: an in-place dispatch would make every exec record a hit. Adapt the plan-worker command's cwd argument and `-C` accordingly; keep `--add-dir` for the routed TMPDIR.
- `PLAN_CODEX_EXTRA_WRITABLE`, exactly these seven roots:
  `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a:/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b:/Volumes/4TB/machine/cache/builds:/Users/owner/dev/machine/toolchains/rust/cargo:/Volumes/4TB/dev/lab/teslatlas-v7/locks:/Volumes/4TB/dev/lab/teslatlas-v7/tmp:/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase`
  (both mirrors, each holding its cargo target `hub/target`; routed build output, which covers the DerivedData path `run-mirror.sh` exports; `CARGO_HOME`; the lab locks, for the heavy-build lock; the lab tmp, for `run-mirror.sh` and this round's build logs; the round's output directory).
- `PLAN_CODEX_NETWORK=1`: C5 tests start loopback listeners. Loopback test servers only.
- The dispatcher starts the job at nice 12; the memory watchdog stays live during the writer's builds (coordinator's duty).
- A sandbox denial (operation not permitted or read-only file system on a root above) ends the round as blocked with cause `sandbox`; that is not a failed approach. Fix the roots and relaunch Codex. Do not fall back to a Claude writer: its transcript cannot be audited under the V2 round pattern without a reviewed runner change.

## Context
- You are the clean-side V2 re-base writer. Your inputs are this brief and the two mirrors `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a` (V2a) and `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b` (V2b). Each hub is the accepted V1 tree plus that part's V2 delta, already placed mechanically: every merge was clean. Each mirror's `inputs/rebase-delta.json` lists the delta files with their line ranges, and `inputs/compile-diagnostics.py` is the compiler-output filter.
- The V2a delta, with new line numbers:
  - `hub/src/auth/credentials.rs` 146, 152, 156-163: D-052, the zeroising decode in `OwnerTokens::from_file_bytes`.
  - `hub/src/application/main/cli.rs` 363-395: the `sign_in` flag on `Setup` and `SetupFleet`.
  - `hub/src/application/main/dispatch.rs` 247-271, 660 and 709: in `run`, the early sign-in and Bootstrap refusals and the ignored `sign_in` field.
  - `hub/src/application/main/tests.rs` 73, 1914, 1945, 1971, 1981, 2182 and 2187: the mod line and the `sign_in` field in existing literals.
  - New files: `hub/src/application/main/credential_sign_in_tests.rs`, `hub/tests/credential_decode_zeroise.rs` and `hub/tests/credential_file_custody.rs`.
- The V2b delta:
  - New files: `hub/src/platform/r78_lifecycle.rs`, `hub/tests/r78_lifecycle.rs` and `hub/tests/support/r78_recording.rs`.
  - `hub/src/platform/mod.rs` line 14: the mod line.
- V1 APIs that changed in V1's last rounds (DEC-041, DEC-042, DEC-045), and how the delta adapts:
  - Five constructors now share one runtime vault: `from_hub_source_db_store_for_admitted_user` (`hub/src/auth/credentials.rs:581`) and `from_hub_source_db_store_observer_for_admitted_user` (`:607`) take the shared vault and keep the store for status; `from_store_for_supervised_start` (`hub/src/auth/fleet_credentials.rs:469`) and `from_store_for_admitted_user` (`:503`) take the shared vault in place of the store; `open_for_runtime` (`hub/src/auth/credential_vault.rs:248`, new) returns that one vault for a store, an admitted user, a data directory and an optional loss observer.
  - The credential connection lease and the admission's vault release (`hub/src/platform/hub_user_process.rs:26`) can be re-taken only under cfg(test). A production build path refuses a second take; V1's integration test `hub/tests/credential_vault_production_claims.rs` asserts it.
  - No delta line or added file names any of these, and no delta test reaches them: the D-052 lines use only the private token validator, one `CredentialError` variant and `Zeroizing`; the binary deltas parse and refuse before configuration load; the two integration tests only decode token bytes. Binary and integration tests link the library without cfg(test), so they run under the production once-per-store rule, and none of them opens a store. Adaptation: none. Do not add a call to any of them, and change no V1 line around them.
- The D-052 neighbourhood in `hub/src/auth/credentials.rs` is byte-identical to the old base: `OwnerTokens` at 135-138, `from_file_bytes` at 142-157, `from_secret_parts` at 165-177, the token validator at 2062-2076, `CredentialError` at 2078-2109 (`EmptyToken` 2080, `TokenTooLarge` 2082, `InvalidTokenBytes` 2084).
- One seam premise is stale: V2a wrote its two refusals and their comments when V1 had no binary-facing vault bridge and no vault sign-in forms. The accepted V1 now has both:
  - the opaque open bridge `open_credential_vault_for_entry` (`hub/src/auth/credential_vault/entry.rs:15`), with `CredentialVaultEntry` and `CredentialVaultEntryError` (`:3-4`), re-exported at `hub/src/lib.rs:27`;
  - in `hub/src/auth/credential_vault.rs`: `open_for_runtime` (248), `open` (262), `credential_pair_presence` (399), `store_supplied_entry` (644), `clear_credential_pair` (658), `begin_sign_in` (668), `store_hub_grant` (684), `finish_hub_grant_aftercare` (730) and `post_clear_scrub` (738).
  The V2a sign-in scope module `hub/src/auth/credential_sign_in.rs` (DEP-1) does not exist. The Bootstrap arm in `run` is still a V2 stub (`C10_UNAVAILABLE_V2`, `hub/src/application/main/dispatch.rs:619-620`). Wiring sign-in and Bootstrap is later V2 work (NG-V2A-002, DEP-1 to DEP-6, L04), not this round; that work must share the one runtime vault from `open_for_runtime` and never open a second one.
- Out of scope, and not regressions:
  - the 137 `C10_UNAVAILABLE_V2` stub sites;
  - the V2 entries of the unavailable ledger, which still fail;
  - the checklist's 68 frozen V2 selectors, which are not implemented yet (held under L08, B04 and G01-V2A).
  You run and record the checklist selections; you do not implement them.
- Hash check values: m2v2a `identity.json` aba3c711395d4a020acd50917fac190d4be023bd689910bba520fb0e4779635a, `approved-inputs.json` f580002fdc208ad15717a99ba3ee824a915bc45c8c56b1eb5cdaaa52a6f67f80; m2v2b `identity.json` 756e8a6e133285648a44fa7cdd71ab1ce39cbce69e29bda67ec2cf3a76c780b1, `approved-inputs.json` 1b297b544e2a3ac68dd1d4ae6264ccddc8dfeddc13dd7727b0ddda0cb2a6ef6e.
- Day rules:
  - Run one cargo process at a time, under the heavy-build lock, with `CARGO_BUILD_JOBS=3` and at most 3 test threads.
  - Start no build while the 1-minute load average (`sysctl -n vm.loadavg`) is above 100.
  - Never call `nice` or `renice`; the sandbox denies priority changes.
  - The full suite is not yours: the coordinator runs it in the night window.

## Read fence (any breach fails the round's audit)
- Read only:
  - files under the two mirrors above;
  - your own logs in `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2-rebase/`;
  - your output directory `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase/`.
  You execute `run-mirror.sh` and `lock-retry.sh` by the literal paths below and never read them.
- Never list, search or read:
  - any other lab directory, in particular the rest of `M2-prep`, the pristine and start trees, the earlier V2 trees and every other mirror;
  - anything in the workspace;
  - Codex or Claude configuration, memory, history or session files.
- Never open, list, search, or name outside an exclusion argument, these files and directories (the crate compiles them; you do not need them):
  - `hub/src/auth/source_token_envelope.rs`;
  - `hub/src/auth/legacy_owner_credentials.rs` and the directory `hub/src/auth/legacy_owner_credentials/`;
  - the directory `hub/src/import/source_db/`;
  - `hub/src/storage/db/credential_pairs.rs`.
  The token reader `OwnerTokens::from_file_bytes` stays opaque beyond the D-052 range.
- Searches:
  - use `rg` only, and only over `hub/src/application`, `hub/src/platform`, `hub/src/auth/credential_vault`, `hub/tests`, or the single files `hub/src/auth/credentials.rs` and `hub/src/lib.rs`, of either mirror;
  - no search over `hub/src` as a whole and no `-C`, `-A` or `-B` context searches over the crate;
  - no `grep -r`, `find` with an action, or `xargs` over the crate.
  Read files in targeted line ranges.
- No command, path, pattern or argument may contain any of the following (letter case does not matter): `teslatlas-service`, `memor`, `m2base`, `m2demo`, `/dirty`, `demolition/`, `quarantined`, `fake_tesla`, `audit-2026`, `oldnew`, `old` as a segment delimited by `/`, `_`, `-` or `.`, `secrets/`, `.codex/`, `comparison`, `teslamate`, `carry-mirror` or `part-V1`.
- Every shell command runs with its workdir set to one of the two mirror hubs. Never rely on a default directory.
- No network beyond loopback test servers, no subagents (`spawn_agent` is a fence hit), no `git`.
- Write hub files only with the patch tool (apply_patch): no heredoc, `sed -i`, `tee` or redirection into a hub file. Shell redirection is only for logs into `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2-rebase/` and for your report files in the output directory.

## Commands (literal paths only, DEC-012; NN is a two-digit run number you increment)
- Prefix A, for m2v2a. Write `cd /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub && CARGO_BUILD_JOBS=3 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/tools/lock-retry.sh 7200 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/run-mirror.sh /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub` in front of each cargo command below.
- Prefix B, for m2v2b: the same with `m2v2b` in both places.
- Logs go to `L=/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2-rebase/`. In each command, write the full literal path, not `L`.
- Input check, once: `shasum -a 256 /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/identity.json /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/approved-inputs.json /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b/identity.json /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b/approved-inputs.json`. Compare with Context. Then check that each file in `inputs/` matches its entry in `approved-inputs.json`. Any mismatch: stop, status blocked.
- Check: prefix, then `cargo check --locked --offline --lib --bins --tests --message-format=json > L/a-check-NN.jsonl 2> L/a-check-NN.err` (`b-` for m2v2b).
- Read a check only through the filter, never the raw JSON:
  - `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/inputs/compile-diagnostics.py < L/a-check-NN.jsonl`, which gives level, code, primary file and line, message hash and counts;
  - `tail -n 3 L/a-check-NN.err`.
- m2v2a tests. Each is prefix A, then the command, with output into `L/a-<name>-NN.log 2>&1`. The expected count is in brackets.
  - `bin`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=3 credential_sign_in_tests:: tests::setup_command_accepts_private_token_files_and_positive_optional_vehicle tests::fleet_setup_is_stdin_only_and_decodes_bounded_fields tests::long_lived_and_sensitive_commands_require_the_instance_lock` [8]
  - `zeroise`: `cargo test --locked --offline --test credential_decode_zeroise -- --test-threads=3` [2]
  - `custody`: `cargo test --locked --offline --test credential_file_custody -- --test-threads=3` [3]
  - `v1`: `cargo test --locked --offline --lib -- --test-threads=3 g24_m2_v1::` [43]
  - `c5`: `cargo test --locked --offline --lib -- --test-threads=3 auth::credentials::tests::refresh_tests::t30_a_write_that_fails_twice_is_retried_at_five_and_fifteen_seconds_without_a_second_request auth::credentials::tests::refresh_tests::t32_an_ambiguous_write_is_recognised_by_its_generation_and_not_written_twice auth::credentials::tests::refresh_tests::t77_a_dropped_caller_does_not_abort_the_exchange_and_its_result_is_adopted auth::credentials::tests::refresh_tests::t87_an_external_write_during_an_exchange_discards_the_successor_and_signs_nothing_out` [4]
  - `production`: `cargo test --locked --offline --test credential_vault_production_claims -- --test-threads=3` [1; V1's production once-per-store guard, DEC-045 item 1]
  - `frozen-lib`: `cargo test --locked --offline --lib -- --test-threads=3 g24_m2_v2:: g24_m2_diagnostics::` [checklist 23; record]
  - `frozen-bin`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=3 g24_m2_cli::` [checklist 29; record]
- m2v2b tests. Each is prefix B, then the command, with output into `L/b-<name>-NN.log 2>&1`. The expected count is in brackets.
  - `r78`: `cargo test --locked --offline --test r78_lifecycle -- --test-threads=3` [18]
  - `doc`: `cargo test --locked --offline --doc -- r78_lifecycle` [4; one runs and three are compile-fail]
  - `frozen-bin`: `cargo test --locked --offline --bin teslatlas-hub -- --test-threads=3 g24_m2_cli::ct100_j_service_duty g24_m2_cli::ct100_k_release_before_restart g24_m2_cli::ct100_l_partial_stops g24_m2_cli::ct100_m_input_and_cancel g24_m2_cli::ct100_n_deadlines g24_m2_cli::ct100_o_storage_pause g24_m2_cli::ct100_q_partial_start_command g24_m2_cli::ct100_transient_pause_reloads_job g24_m2_fixture::ordinary_binary_rejects_fixture_protocol` [checklist 9; record]
  - `frozen-feature`: `cargo test --locked --offline --bin teslatlas-hub --features credential-relocation-fixture -- --test-threads=3 g24_m2_fixture::fixture_context_is_required_before_effects g24_m2_fixture::fixture_paths_cannot_escape_synthetic_root g24_m2_fixture::fixture_sign_out_uses_recording_service_backend g24_m2_fixture::fixture_service_queries_have_no_system_fallback g24_m2_fixture::fixture_rejects_owner_service_identity g24_m2_fixture::fixture_rejects_unapproved_child_or_command g24_m2_fixture::fixture_fault_mode_retains_service_isolation` [checklist 7; record: the feature entry is held under B04, so cargo refusing the feature is the expected outcome]
- Read a test log only through:
  - `grep -E '^test result:|^test .* FAILED$|^    [A-Za-z0-9_:]+$|^running [0-9]+ test|^error' LOG`;
  - for a failure in a delta test, `grep -A3 'panicked at' LOG`.
  LOG is one of your literal log paths.
- Lock busy (exit 75 after the 7200-second wait): keep reading and editing, then retry the same command, up to 3 times. Never kill anything or clear the lock.

## Task
1. Run the input check. Run Check once on each untouched mirror. Record the error and warning counts per file. Record any warning whose primary line falls in a delta range.
2. REB-API-01, in `hub/src/application/main/dispatch.rs` of m2v2a, new lines 247-271 (V2a's `run`, NG-V2A-002):
   - rewrite only the two explanatory comments so they state the current premise from Context: the bridge and the vault forms exist in V1, with `open_for_runtime` as the single runtime vault; the sign-in scope module does not; routing sign-in and Bootstrap through them is later V2 work;
   - keep both refusals, their position before configuration load, and their error kinds and texts byte-identical;
   - do not call the bridge or any vault form.
3. REB-API-02, in `hub/src/application/main/credential_sign_in_tests.rs` of m2v2a:
   - update the module comment (line 3) to the same premise;
   - keep every test name and assertion unchanged;
   - record that the name `bootstrap_refuses_before_config_when_vault_bridge_is_unavailable` now has a stale premise, as gap REB-GAP-01.
4. If Check reports an error or a new warning caused by a delta, fix it inside that delta's lines and files. Change no V1 line, and do not change `Cargo.toml`, `Cargo.lock`, `inputs/`, `identity.json` or `approved-inputs.json`. Anything else that a fix would need is a needs-grant gap (`REB-NG-n`: path, declaration, reason), not an edit.
5. Run Check again, then all the selections above. Control rule for a failure in a V1-owned test (the three existing `tests::` names in `bin`, or any test in `v1`, `c5` or `production`): run the same selection once on m2v2b (prefix B, logs `L/b-control-<name>-NN.log`), whose crate has no V2a change. If it fails there too, record it as gap `REB-V1-n` (V1 behaviour, test name, both logs) and do not edit; if it passes there, the cause is in a V2a delta and step 4 applies. Each focused selection must show its expected count with 0 failed and 0 ignored. For the frozen selections, record the selected count; 0 is expected and is PENDING L08 (V2b feature: B04), not a failure of this round.
6. Write `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase/report.json` with:
   - for each mirror: the input-check result, the first and last check counts, and any warnings in delta ranges;
   - for each selection: argv, rc, and the running, passed, failed and ignored counts, with FAILED names;
   - your edits as `{id, file, new_lines, why}`;
   - gaps with ids.
   Also write `notes.md` there, at most 60 lines. Names, paths, hashes and counts only: no code and no test output text.

## Stop rules
- Two-approach limit: after two distinct failed approaches on one target (one test, one compile cluster or one seam), stop work on that target and record it as a gap with the approach count. Then continue with independent work.
- This round is the task's approach 1. If it fails, the coordinator may start one fresh approach from a checkpoint summary; a second failure stops M01-T04 and goes to G.
- Stop with status blocked if a delta cannot compile without changing a V1 line or a file outside the delta.
- A missing fact or authority is a gap (identifier, file, why nothing in this brief serves), never an invention.

## Constraints
- Write only:
  - the delta files of the two mirror hubs, inside the delta ranges or the two REB-API comment sites;
  - `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2-rebase/`;
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase/`.
- Do not write `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T04`: the coordinator copies your report there.
- No deletions outside your own logs. No pushes, merges, commits or branch changes (the mirrors are not repositories).
- Quote no code in the report, the notes or the RESULT.

## Done when
- Both final Checks exit 0, with no warning whose primary line is in a delta range or at an edit of yours.
- m2v2a: bin 8, zeroise 2, custody 3, v1 43, c5 4 and production 1, each with 0 failed and 0 ignored.
- m2v2b: r78 18 and doc 4, each with 0 failed and 0 ignored.
- The four frozen selections are run and recorded.
- REB-API-01 and REB-API-02 are done as stated.
- `report.json` and `notes.md` exist.
- End with the RESULT block of the output contract. Its summary gives:
  - status;
  - the counts for each selection, with FAILED names;
  - the frozen-selection counts;
  - the files you changed in each mirror;
  - the gap count, with ids;
  - the path of `report.json`.

## Coordinator, after the RESULT (not the writer's steps)
1. Copy the Codex exec log of this dispatch (the plan-worker stderr file), unmodified and nothing else, to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/logs/rebase-1/log.txt`. Move the writer's build logs from `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/m2v2-rebase/` to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/logs/rebase-1/writer-logs/`. Copy `part-V2/rebase/report.json` and `notes.md` into `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T04`.
2. Run `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V2`. The rebase round must show zero real and zero unverifiable hits. The earlier V2 rounds keep their own open hits until they are classified, as M01-T08 did for E, K, S and M.
3. Freeze the review snapshots:
   - `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/m-snapshot.py /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/rebase-pristine /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/rebase-round-1`;
   - the same for v2b into `part-V2/v2b/rebase-round-1`.
   Their `draft.diff` against the pristine is the mutant scope, cut to the owned extents. Then re-run `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/fence-scan.py` on each snapshot with its `rebase-base-record.json`: expect identity lines only for the delta files.
4. Night window: run `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V2` and the full library suite of each mirror. The frozen selections fail until the V2 bindings are confirmed or V2 is completed (PREP-M01-T04 analysis section 3). Then REV-M01-T04.

## V1 final snapshot (coordinator, after V1 round 12)
- V1 is final at snapshot round-4 (tree `c10b40374cb6e7fa12022b406e77058b0d57b25db19fa5be05a1808f51c20709`). It is identical to round-3 except two Collector test files (`collector/tests/loop_waiting.rs`, `collector/tests/supervised_fix2.rs`; DEC-048). The V2 sheet's round-3 file:line references to V1 interfaces stay valid.



## Coordinator amendments (relaunch after REB-SANDBOX-01 and REB-AUDIT-01)
- Load check: the coordinator checked the load at launch, and the heavy-build lock serialises builds. The sandbox denies `sysctl`, so do not query the load. Record `load_check: delegated_to_coordinator` in `report.json` and continue. This is not a sandbox block.
- Do not run `clean-development doctor` and do not read the clean-development skill or any file outside your read fence. Storage routing is already configured for this job. The owner's standing rule is that clean-development issues are left alone, and this brief's read fence outranks generic session guidance for this task. If any instruction seems to require such a read, skip it and note it under `notes.md`.
- Your previous attempt (`part-V2/logs/rebase-2`) changed no mirror file. Overwrite `part-V2/rebase/report.json` and `notes.md`, and keep its gaps REB-AUDIT-01 and REB-GAP-01 in the new report as inherited.
- Copy the exec log to `part-V2/logs/rebase-3/log.txt` if the brief's step asks for it; the coordinator's run-job already writes that file.

## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T04

## RESULT M01-T04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a) but not in your worktree, such as `.venv`, link it in (`ln -s /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

- For this task the work directory above is not writable and is outside your read fence: write longer material only to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase/`. Commit nothing (the mirrors are not git repositories).
