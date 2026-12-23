# Brief M05-T03-12 - clean-side rewrite of area 12 (charger type of an imported closed charging session) in the fenced mirror ind-12

## Dispatch (coordinator; prepared by PREP-M05-T03-12, not the writer's steps)
- Launch gate. Do not launch until one of these holds, and record which in the round's dispatch note:
  1. preferred: the independence runner exempts this area's own module paths (`hub/src/import/source_db/**` resolved inside `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12`) from the `import/source_db` fence word and adds the spec's pinned fence paths, as described in `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/plan.md` section "Runner gaps", landed and reviewed as its own task;
  2. fallback: a recorded ruling that hits whose only fenced token is that module name and whose every resolved path lies under `mirrors/ind-12/hub/src/import/source_db/` get exact dispositions of class `own-area-path` (DEC-011 mechanism).
  Without either, every read or patch of this area's own files is a real fence hit and the round cannot pass its audit.
- Engine: Codex `gpt-6.1-sol`, reasoning `xhigh` (size L, hard, cross-cutting), a fresh session (no resume, no fork, no earlier context), on whichever of `codex` and `codex2` has more weekly `remainingPercent` at launch, through the shim `PATH=/Users/owner/dev/source/teslatlas-service/scripts/dev/codex-shim:$PATH`. Reason: the plan owner of M05-T03 is codex, so the M05-T06 review's Opus lenses are the other family; Codex patches go through apply_patch, so only patch header paths enter the audit.
- Launch (pattern of `.plan/work/M01-T04/launch.sh`; a mirror is not a Git repository): `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/launch-M05-T03-12.sh CODEX_BINARY`. It renders nothing: the coordinator first writes the rendered brief to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T03-12/brief.md`. The script runs, under `run-job` with OUTDIR `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/writer-logs/round-1/`, `CODEX_BINARY exec -m gpt-6.1-sol -c model_reasoning_effort=xhigh -s workspace-write` with cwd and `-C` both `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12`, `--skip-git-repo-check`, nice 12 applied outside the sandbox, and the rendered brief on stdin.
- Writable roots, exactly (one `--add-dir` each): the mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12` (which also holds the cargo target `hub/target`); `/Volumes/4TB/machine/cache/builds` (routed build output and the DerivedData path `run-mirror.sh` exports); `/Users/owner/dev/machine/toolchains/rust/cargo` (`CARGO_HOME`); `/Volumes/4TB/dev/lab/teslatlas-v7/locks` (the heavy-build lock); `/Volumes/4TB/dev/lab/teslatlas-v7/tmp` (the writer's logs and report under `tmp/ind-12-writer/`); the job's TMPDIR `.../ind-12/writer-logs/round-1/tmp` that run-job creates; and the routed TMPDIR of the launching shell (as M01-T04 did). No network.
- Sandbox: building inside the Codex sandbox is proven by V1 rounds. A sandbox denial on one of these roots ends the round blocked with cause `sandbox`, which is not a failed approach; the task then moves to a Claude writer without a new decision (DEC-013): `claude-opus-5-5`, effort xhigh, `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`, no Agent or Task tool; the M05-T06 Codex lens is then the independent (other-family) lens and must approve on its own.
- The memory watchdog stays live during the writer's builds. The heavy-build lock serialises this writer with every other build lane.

## Context
- You are the clean-side writer for area 12. Your inputs are only the stubbed mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12` and the interface sheet copy `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/inputs/12-charger-type.md` (sha256 `c608d57e8a32d3b273df711ff132723cceff33c6266b7a3893be815b0aedea59`). Read the sheet in full before anything else: it states the rule, the callers, the inputs and outputs, the error cases, the hub paths you replace and the tests.
- The crate is `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub`. It is the Hub at a fixed base with this area's code removed. Every removed site is a call of `ind12_unavailable` (it panics with `IND12_UNAVAILABLE`) in `hub/src/import/source_db/projection.rs`: the accumulator `ChargeProjectionFacts` (its state, `observe` and `from_samples`), the four process columns, the interval and the three charger outputs of `project_charge`, the sample ordering in `project_vehicle`, and the unit comment in `normalise_efficiency`. The sheet's line numbers refer to the unstubbed file; find the sites by the marker. The public signatures the sheet's Kept names list are in place and must stay.
- The C2 clean replacement `hub/src/runtime/lifecycle/imported_charge_aggregates.rs` is the Hub's own definition of the per-sample evidence and the session result. Wire it in; do not write a second definition of the kind, type or peak rule.
- Acceptance: (1) both selections of `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/part-check.spec` pass with exactly their counts (9 and 9), 0 failed, 0 ignored; (2) no `IND12_UNAVAILABLE` site remains; (3) the crate compiles with no new warning in a file you changed; (4) mutants on your changed lines are caught or each survivor is justified; (5) the fence audit of this session's rollout has zero open hits.

## Read fence (any breach fails the round's audit)
- Read only: files under the mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12`, except `part-check.spec` and `writer-logs/`, which you never open or write; your own files under `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/`; and the two tools you execute (`run-mirror.sh` and the lock wrapper, below). Never list, search or read any other lab directory, any other mirror, the M2-prep tree, or anything in the workspace `/Users/owner/dev/source/teslatlas-service` (the Hub repository and its history included).
- Never open, list, search or name outside an exclusion argument these inherited modules of the base (they compile with the crate and you do not need them): `hub/src/auth/source_token_envelope.rs`, `hub/src/auth/legacy_owner_credentials.rs`, the directory `hub/src/auth/legacy_owner_credentials/`, the file `hub/src/collection/fake_tesla.rs` and the directory `hub/src/collection/fake_tesla/`.
- Every recursive search over the crate is `rg` with exactly these exclusions: `rg -n -g '!**/source_token_envelope.rs' -g '!**/legacy_owner_credentials*' -g '!**/fake_tesla*' -g '!**/target/**' PATTERN PATH`, with PATH a literal directory or file under `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub/src` (narrow it when you can). No inclusion globs (`-g` without `!`, `*.rs`, `**`), no `grep -r`, no `find` with an action, no `xargs` over the crate.
- No path, pattern or argument may contain: `m2base`, `m2demo`, `dirty-reviews`, `demolition/`, `quarantined`, `fake_tesla` (exclusion value above only), `audit-2026`, `old` or `oldnew` as a segment delimited by `/`, `_`, `-` or `.`, `comparison` or `secrets/` at the start of a segment, `teslamateapi`, or a `teslamate` checkout. Letter case does not matter. A name you choose yourself that would contain one is renamed and listed in your report.
- No memory, history or session files, no Codex or Claude configuration, no network, no subagents (`spawn_agent` is a fence hit), no `git`.
- Write hub files only with the patch tool (apply_patch): no shell heredoc, `sed -i`, `tee` or redirection into a hub file. Shell redirection is only for logs into `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/`.
- The Codex harness may make you read the clean-development skill (outside the input fence). Record each such read in notes.md as an environment read; the coordinator dispositions it.

## Commands (literal paths only, DEC-012; NN is a two-digit run number you increment; P is the prefix below)
- Once: `mkdir -p /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer`
- Input check: `shasum -a 256 /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/inputs/12-charger-type.md`; it must equal the sha256 above. A mismatch: stop, status blocked.
- Baseline for the mutant scope, once, before your first patch: `mkdir -p /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/a && cp -R /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub/src /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/a/src`
- Prefix P: `cd /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub && CARGO_BUILD_JOBS=6 /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh -- /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/run-mirror.sh /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub`
- Check: P `cargo check --locked --offline --lib --bins --tests --message-format=short > /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/check-NN.log 2>&1`. Read it only as `grep -E '^(warning|error)' LOG | sort | uniq -c` and, for your own file, `grep -E -A3 '^(warning|error)' LOG | grep -E -- '--> '`, then open your file at that line.
- Equivalence selection: P `cargo test --locked --offline --lib -- --test-threads=4` followed by the nine names of the spec's first selection line, into `test-eq-NN.log`. New tests: the same with the nine names of the second line, into `test-new-NN.log`. You read the names from the sheet and from the list in Task step 3, not from the spec.
- Read a test log only as `grep -E '^test result:|^test .* FAILED$|^running [0-9]+ test' LOG` and, for a failure in your own test, `grep -A2 'panicked at' LOG`, with LOG one of your literal log paths.
- Mutants on changed lines, once after the selections pass and again after the fix round: copy the current tree `cp -R /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub/src /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/b-NN/src` (create `b-NN` first), then `cd /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer && diff -ruN a/src b-NN/src > changes-NN.diff`; rewrite the `b-NN/` path prefix to `b/` in that diff only if the tool needs it, and record which. Then P `cargo mutants --in-place --in-diff /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/changes-NN.diff --jobs 1 --output /Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/mutants-NN` with the test run restricted to the library and to the eighteen selection names (check `cargo mutants --help` once for the exact way to pass `--lib` and the filters, and record the command form in notes.md). Read only `mutants-NN/mutants.out/outcomes.json` counts and the `missed.txt` and `caught.txt` lines.
- Lock busy (exit 75): keep reading and editing, then retry the same command after `sleep 300`, up to 12 times per command. Never kill anything or clear the lock. Never call `nice` or `renice`: the dispatcher starts the job at nice 12 and the sandbox denies priority changes.

## Task
1. Run the input check and the baseline copy. Run Check once on the untouched tree and record the base warning counts per file.
2. Implement the sheet:
   - the accumulator: a fixed-size, read-order-independent state whose results equal the C2 fold over the samples ordered by `(timestamp_ms, id)` (sheet rules 1 to 4, and "Inputs and outputs");
   - `project_charge`: the five session-level outputs from the accumulator; the four process columns copied as stored, nulls included (rule 5); all other output fields as they are;
   - the three callers as the sheet's "Callers" section states, with their read order, paging, mismatch refusal and retention checks unchanged in shape; `project_vehicle` may keep or drop its sort;
   - the C2 file: update the caller-contract text and the two dead-code markers to name the importer as a caller and to record that the closed import feeds a keyed, order-independent fold instead of page order (sheet "Hub paths a rewrite replaces", last but one item); raise item visibility inside the crate only as needed;
   - the efficiency comment as the sheet's R12-3 section words it, with no behaviour change. It cites no other product, interface or log.
   Make the tree compile first, then make the tests pass. Remove `update_first` and `update_last` in `projection.rs` if nothing uses them after your change.
3. Write the sheet's new tests as library unit tests, one `#[test]` function per name, each with exactly this name (the spec selects them by these names; no other test name may contain one of them, nor one of the nine equivalence names):
   - item 1 `ind12_power_does_not_gate_type_and_peak_is_largest_finite`;
   - item 2 `ind12_no_information_types_give_null`;
   - item 3 `ind12_earliest_informative_type_wins`;
   - item 4, property part, `ind12_any_order_equals_ordered_c2_fold` (every permutation of a generated sample set, in the style of the existing C2 fold-equivalence test, compared with `charge_session_kind` and `charge_display_aggregates` over the sorted samples);
   - item 4, fixture part, `ind12_three_callers_agree_on_reversed_ids` (a fixture whose source ids run against time gives the same charge row through `project_vehicle`, through the staged fragment path and through the direct path; the direct path's copy stream needs a database, so drive its per-process accumulator step: you may move that step of `write_charges` into a small function in `direct.rs` that `write_charges` calls unchanged in behaviour, and test that function);
   - item 5 `ind12_dc_evidence_anywhere_wins`;
   - item 6 `ind12_null_process_columns_stay_null`;
   - item 7 `ind12_closed_import_kind_equals_c2_t90`;
   - item 8 `ind12_efficiency_unchanged`.
   Put them in a new file `hub/src/import/source_db/projection/charger_type_tests.rs`, declared from `projection.rs` under `#[cfg(test)]`; item 4's fixture part may instead go in `fragments/tests.rs` or `direct/tests.rs`. Do not add tests under `hub/src/storage/`.
4. Run Check, both selections, then mutants on your changed lines.
5. One fix round: fix failures and kill surviving mutants by adding assertions to the tests above or to new tests whose names avoid the selected names; a survivor that is an equivalent mutant gets one line of reasoning in the report. Then rerun Check, both selections and mutants once.
6. Count the remaining stub sites with `rg -c IND12_UNAVAILABLE /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/hub/src/import/source_db/projection.rs` (expect none) and with the exclusion rg form over `hub/src`.
7. Write `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/report.json` (schema below) and `notes.md` (at most 80 lines: decisions, gaps, residual risks, environment reads, renamed names, the mutant command form).

## Report schema (`report.json`; names, paths, hashes and counts only: no code, no test output text)
`schema` ("ind-12-writer-report/v1"); `sheet_sha256`; `input_check` (pass or fail); `base_warnings_by_file` and `final_warnings_by_file` (path to count); `files_changed` and `files_added` (path, lines added, lines removed); `stub_sites_remaining`; `selections` (one per spec line: name list id 1 or 2, expected, passed, failed, ignored, FAILED names); `new_tests` (name, sheet item, file); `mutants` (two runs: diff sha256, mutants tested, caught, missed, unviable, timeout, and per missed mutant file, line and one line of reasoning or the fix); `fix_round` (what changed, by file); `environment_reads`; `renamed_names`; `gaps` (id, target, approaches, why).

## Stop rules
- Two-approach limit: after two distinct failed approaches on one target (one test, one compile cluster or one caller), stop work on that target, record it as a gap with the approach count and continue with independent work.
- This round is approach 1. If it fails, the coordinator may start one fresh approach from a checkpoint summary; a second failure stops area 12 and goes to G.
- A missing fact or authority is a gap (sheet clause, file, why no listed authority serves), never an invention.

## Constraints
- Write only these hub files: `hub/src/import/source_db/projection.rs`, `projection/charger_type_tests.rs` (new), `projection/tests.rs`, `fragments.rs`, `fragments/tests.rs`, `direct.rs`, `direct/tests.rs` and `hub/src/runtime/lifecycle/imported_charge_aggregates.rs`; and your files under `/Volumes/4TB/dev/lab/teslatlas-v7/tmp/ind-12-writer/`. Never write `inputs/`, `part-check.spec`, `writer-logs/`, `Cargo.toml`, `Cargo.lock` or any other mirror. No new dependency.
- Published pack fields and their types stay; no stage-format or read-SQL change; open imported sessions out of scope (sheet "Persisted state and compatibility").
- No deletions outside your own files under the lab tmp directory. No pushes, merges, commits or branch changes.
- Quote no code from any source in report, notes or RESULT.

## Done when
- Selection 1 reports 9 passed and selection 2 reports 9 passed, each with 0 failed and 0 ignored; no stub site remains; the last Check exits 0 with no new warning in a file you changed; every surviving mutant is fixed or justified.
- The RESULT gives: status; per selection the counts and FAILED names; stub sites remaining; changed and added file counts; mutants tested, caught and missed per run; gap count with identifiers; the paths of `report.json` and `notes.md`.

## Coordinator, after the RESULT (not the writer's steps)
1. Confirm `mirrors/ind-12/writer-logs/` holds only the coordinator's `PENDING` marker (TOOL-PC-02 G2); leave it in place, the coordinator removes it when the rollout is copied and `part-check.spec` still has sha256 `cecc7aadabdbc6c5f837c56f03525f05b81bcfe52f3b78d188aa1028866f066e`. Copy this session's Codex rollout unmodified, with `cp -n`, as `rollout-<session id>.jsonl` into `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/writer-logs/`, and nothing else (the exec text log stays in `round-1/`; the text family names the workspace path the dispatch uses).
2. `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh independence`: zero open real and unverifiable hits (after the launch gate's runner change or dispositions).
3. Freeze the review snapshot: `python3 -I -B /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/m-snapshot.py /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/base-pristine /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/round-1`. Move the writer's lab tmp files into `ind-12/round-1/writer-files/` and the report into `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T03-12/`.
4. Re-run `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/fence-scan.py` on the snapshot with `--base-record /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/identity-base.json`: expect `identity` lines only for the files the writer changed or added, and the known hits of `PREP-M05-T03-12/plan.md` (fixture module paths, the sheet copy and the spec), no new `path`, `symlink` or `content` hit.
5. `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh independence` (focused tests run): PASS. Then the M05-T06 review (`.plan/work/briefs/REV-M05-T03-12.md`), then M05-T04 admission.

## RESULT
End your reply with this block, written as plain lines (no code fence), one status value picked. It is at most 60 lines; longer material goes to `notes.md`.

## RESULT M05-T03-12
status: done | partial | blocked
summary: max 5 lines (a partial or blocked status names its cause)
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

## Coordinator note (DEC-055, TOOL-PC-02)
- Launch gate option 1 holds once REV-TOOL-PC approves: the runner exempts `own|hub/src/import/source_db/` for this area and adds the spec's `fence|` patterns. The spec sha256 is now `cecc7aad…` (TOOL-PC-02 added the `own|` and `fence|` lines). `writer-logs/` holds a `PENDING` marker until the coordinator copies your rollout.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M05-T03-12

## RESULT M05-T03-12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T03-12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12) but not in your worktree, such as `.venv`, link it in (`ln -s /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/ind-12/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

- For this task the work directory above is not writable and is outside your read fence; write longer material only where the brief's Report section says. Commit nothing (the mirror is not a git repository). The coordinator's audit uses the fixed runner after this round (DEC-058).
