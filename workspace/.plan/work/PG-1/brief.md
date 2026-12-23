# Brief PG-1-FINISH - finish PG-1 round 2 on its branch

Hub worktree /Volumes/4TB/dev/work/worktrees/hub/PG-1 on task/PG-1-pg1 at 6849c829. Continue from the branch state; do not restart. The previous run wrote the round 2 fixes for /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-PG1/findings.md (gate total after release, resume guard, per-run phase accumulation HandbackRun) and five tests (pg1_finding1/2/3), then was stopped by the review pause. Its brief: /Users/owner/dev/source/teslatlas-service/.plan/work/PG-1/brief.md (scope and outcome unchanged); its progress: .plan/work/PG-1/progress.md.

Left to do: (1) the Hub quick gate (rule 25 of DAY-RULES); (2) show each finding test fails with its fix reverted and passes with it (revert locally, run the one test, restore); (3) notes.md Round 2 section; (4) commit on the branch with a pathspec. Do not run a full suite.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md, all of it, including the machine-load lines and the "reviews keep finding" list (rule 27). Any cargo command beyond one changed-file check goes through `~/dev/planner/manager/slot --label tesatlas-pg1 -- nice -n 15 <cmd>` with `-j 3`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PG-1

## RESULT PG-1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/PG-1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/PG-1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label PG-1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/PG-1/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
