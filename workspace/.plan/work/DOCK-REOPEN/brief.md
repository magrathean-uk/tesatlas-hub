# Brief DOCK-REOPEN round 3 - one narrow fix from the Codex re-check

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Your worktree /Volumes/4TB/dev/work/worktrees/hub/DOCK-REOPEN on task/DOCK-REOPEN-dockreopen2 at 3dd34618. Continue there.

The re-check closed rounds 1 and 2 and found one new P2: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-DOCK-REOPEN/findings.md, "New finding" (read only that section). When first-run presentation is refused (showFirstRunOnboarding() returns nil, e.g. during Delete Hub and Data), the reopen callback drops the result and returns false, so a Dock click does nothing. One outcome: the presentation result propagates; when first-run presentation is refused the reopen raises the dashboard (the round-1 behaviour when no onboarding window is open). Add one test through the real `applicationShouldHandleReopen` with the recorded-presentation seam that fails on 3dd34618 and passes after. Nothing else changes.

Scope: AppDelegate.swift (and MainWindowController.swift only if the result cannot propagate otherwise), HubRenameMigrationTests.swift. Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads.

NEVER launch any app on this Mac: no repro .app, no `open`, no XCTest run, no test run at all (DAY-RULES 23). Build only: `run-job --timeout 3000 /Volumes/4TB/dev/work/jobs/dockreopen/r3-build-1 -- ~/dev/planner/manager/slot --label tesatlas-dockreopen --wait 2400 -- nice -n 15 /Volumes/4TB/dev/work/jobs/dockreopen/build.sh` with `echo 45 > <outdir>/expect` first, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 3100 <outdir>`; once only; if deferred or timed out, commit and report `status: done-unverified`. Run the four repository gates. Commit with a pathspec; never push, merge or switch branches. Add a "Round 3" section to /Users/owner/dev/source/teslatlas-service/.plan/work/DOCK-REOPEN/notes.md (change, test name, build result, G's test command updated).

Acceptance: BUILD-FOR-TESTING-OK, gates pass, clean tree.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DOCK-REOPEN

## RESULT DOCK-REOPEN
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DOCK-REOPEN/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DOCK-REOPEN/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label DOCK-REOPEN -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DOCK-REOPEN/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
