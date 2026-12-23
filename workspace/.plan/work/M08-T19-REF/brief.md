# M08-T19-REF - no private plan path in a source comment, before the candidate lands

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label `prio-M08-T19-REF`; all eleven rules). Your branch is new, cut from `night/candidate-a-20261118` (110f5882: main, M08-T19 and M08-T25; its whole Rust suite passed tonight).

Why. The public repository's source never names the private plan folder: main has no such mention. The candidate adds one, in `src/import/source_db/importer/seam_physical_route_handback_tests.rs`, the doc comment that ends "Run by hand only; see `.plan/work/M08-T19/measure.md`." It must go before the candidate is pushed.

The task:
1. Reword that doc comment so that it stands alone: one or two sentences that tell a reader of the repository how to run the measurement by hand (which test, that it is ignored by default, what it prints), without naming any path outside the repository. You may read the private note at `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/measure.md` to get the facts right; do not quote it.
2. Search the candidate's whole diff against `origin/main` for other added lines that name `.plan/`, `/Users/` or `/Volumes/`, and repair each the same way. Report each one.
3. Comments only. No code, no test and no behaviour changes.

Verify in one lane entry, started as rule 2 says: `cargo check --locked --all-targets`, then the four gates. No test run is needed for a comment.

Done when: `git diff origin/main..HEAD | grep -E '^\+' | grep -cE '\.plan/|/Users/|/Volumes/'` prints 0, the check and the gates pass, and the RESULT names your commit.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T19-REF

## RESULT M08-T19-REF
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T19-REF/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T19-REF/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T19-REF -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
