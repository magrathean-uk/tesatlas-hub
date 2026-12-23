# ASTRA-B1-FIX - two tests of the binary fail on the review's merge branch

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (label ASTRA-B1-FIX; all eleven rules; at night the same lane command passes straight to the host's build slots). Your branch is new, cut from task/ASTRA-B1-INT-astra-b1 at 3d3ae142: main as of 1a543384 with twenty pull requests of an outside review merged as true merges, and twelve small changes made at their intake. The record of that branch: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/integration.md`; the readers' verdicts: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/part-15.md` (storage) and the other `part-NN.md`.

What happened. The night's whole test run on a branch that holds 3d3ae142 (together with three other branches) failed three tests, each again when run alone (logs: `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/out/alone-*.log`, the whole run `out/full.log`):
- `tests::doctor_does_not_create_or_initialize_a_missing_data_directory` (binary, `src/application/main/tests.rs:1672`): the error no longer contains "cannot inspect hub catalogue".
- `tests::immutable_diagnostic_waits_for_a_transient_wal` (binary, `src/application/main/tests.rs:1719`): the diagnostic refuses with `UnsafeSharedSqlite(".../hub.sqlite-wal")` instead of waiting until the write-ahead log is gone.
- `sync::hub_pack::tests::delta_v2_fixtures_regenerate_deterministically_and_validate_lineage` (library, `src/sync/hub_pack/tests/deltas.rs:669`): a regenerated pack is not found under its digest among the fixtures.
By reading, the first two come from pull request 25 on this branch (5a57d082 "admit catalogue paths before every connection open", with the intake change dc084b6f), and the third from another branch (an update of the bundled SQLite), not from this one. Nobody ran the binary's tests on this branch: the outside review ran on Linux and the merge ran focused tests.

The task:
1. Reproduce first, in one lane entry: the three tests by name on your branch (3d3ae142) and, in the worktree `/Volumes/4TB/dev/worktrees/hub/M08-T24` (main, 7a6e17b5; build and test only, change nothing there), the same three. Report the six results. If the first two do not fail on your branch, or fail on main too, stop and report that; the reading above is then wrong. If the third fails on your branch, say so and leave it: it is not yours to fix.
2. `doctor` on a missing data folder keeps its words and still creates nothing. The product's refusal texts do not change through this review: find where the new admission answers before the old error and make the old error stand for this state. Change the test only if the old words were wrong for the state, and then say why.
3. The immutable diagnostic still waits for a write-ahead log that SQLite itself would leave: SQLite creates that file with the catalogue's mode, the test's witness file is written with the process's default mode. A write-ahead log with an unsafe mode is refused: that is the pull request's point and it stays. Make the test's witness what SQLite would leave, so that the wait is tested again, and add a test that a write-ahead log with an unsafe mode is refused if the branch has none.
4. Then run the whole binary test target (`cargo test --locked --bin tesatlas-hub`) and the library's storage tests (`cargo test --locked --lib storage::`) and repair any other test that the merged pull requests broke, by the same rule: the product keeps its words and its behaviour unless a pull request's verdict says otherwise; a test changes only where it built a state that the product never produces.

Limits: the files of the storage path admission and of the two tests; nothing else of the twenty pull requests is reopened. No schema change. Commit each point on its own with a conventional message; never push.

Verify in one lane entry at your final commit: `cargo check --locked --all-targets`; `cargo test --locked --bin tesatlas-hub`; `cargo test --locked --lib storage::` and `catalogue_path_admission`; Clippy with `-D warnings`; all four gates.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/notes.md`: the six results of point 1, what you changed for each test and why, and anything else you found broken. Done when: the two tests pass, the whole binary target and the storage tests pass, and the RESULT names your final commit.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ASTRA-B1-FIX

## RESULT ASTRA-B1-FIX
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B1-FIX/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B1-FIX/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label ASTRA-B1-FIX -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
