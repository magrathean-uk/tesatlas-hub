# INTEG-20261119 fix - three floor-preservation tests after the v81/v82 rungs

Same worktree and branch (head df2a1360). The night suite in /Volumes/4TB/dev/jobs/teslatlas-service/night-20261119/out/full.log failed exactly three tests, each also alone:
storage::db::g24_m1_suffix::floor_store_preserves_populated_tables (g24_m1_suffix.rs:104: collector_account_state row now has three extra columns, Integer(0)-style defaults), storage::db::tests::g2_4_m1::m1_t3_floor_fixture_rows_survive_to_head (g2_4_m1.rs:305), storage::db::tests::g2_4_m1::m1_t4_import_readers_equal_stepwise_store (g2_4_m1.rs:491).
Cause to confirm: the FIX-B2 schema rungs (v81/v82) add columns to collector_account_state (and possibly other floor tables); the preservation tests compare whole rows. Fix the tests so they still prove every floor value survives and the new columns get their documented defaults; do not weaken them to skip tables. If the migration itself loses data, fix the migration instead and say so.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. Heavy runs are on a manager hold right now; day-lane.sh waits by itself until the hold is lifted, so just start your lane job and wait for its .done in the foreground (it may take hours; that is expected). Lane: the three tests, then cargo test --locked --lib storage::db::, then clippy -D warnings. Commit with pathspecs. Notes appended to /Users/owner/dev/source/teslatlas-service/.plan/work/INTEG-20261119/notes.md. End with the RESULT block.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INTEG-20261119

## RESULT INTEG-20261119
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261119/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261119/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label INTEG-20261119 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
