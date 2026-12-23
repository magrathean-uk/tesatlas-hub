# Brief REV-HB1 - correctness review of Hub PRs #302 and #271 (macOS app)

Read-only review; leave source unchanged; no builds, no app launch, no XCTest (DAY-RULES 23). Hub repo /Users/owner/dev/source/teslatlas-service/hub; PR heads are local refs refs/remotes/origin/pr/302 and refs/remotes/origin/pr/271, both on base 3fe86550. Review `git diff 3fe86550...origin/pr/302` and `git diff 3fe86550...origin/pr/271`. Context: /Users/owner/dev/records/teslatlas/review-runs/hub-12-macos-app/report.md (the findings these PRs fix; #302 fixes blocker issue #185, Delete Hub and Data can remove encrypted backups) and the PR bodies in /Users/owner/dev/records/teslatlas/review-runs/pr-data/hub-prs.json. The fixes were written by Codex; you are the independent other-family review.

Question per PR: does it fix its finding completely without breaking another path (data removal, rename migration, Dock reopen)? Do its tests fail without the fix? Grade every finding blocker (ships broken, leaks, loses data, breaks install or build), medium, low or speculative (no demonstrated failure), with path:line and evidence. No style.

Write findings to findings.md in your work directory. RESULT block: verdict per PR (approve / changes required) and counts per grade.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-HB1

## RESULT REV-HB1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-HB1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-HB1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-HB1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-HB1/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
