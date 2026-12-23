# Brief REV-CX-RECHECK-ISS60 - one bounded re-check of the issue #60 repair

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/BATCH-A1-a1 frozen at 01acdb15. The repair is `git diff 4c6c8754..01acdb15` minus the merge de8fc4fb of the already reviewed and landed storage work (main is 5c30476e): commits 4b61a461, 72c4e4cb, 2cbceeb5, 4b2ea74b, 4ec6c56f, c8ab24be, 01acdb15. Original findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md. Author's table of finding, fix and test: the end of /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

Task: for each of the seven findings say CLOSED or OPEN with file and line. Then report only new P1 or P2 defects the repair introduced. No style, no P3, one pass. Two points to judge explicitly:
1. Finding 3's fix: any compatibility-only import now refuses the vehicle's physical head until the next import that records a capture, also on stores that had no revision before. Can a normal installed store (full imports with captures, live collection hand-backs, no compatibility-only import) ever reach that refusal, on upgrade or in daily use? Can a store be left with no way to publish a head again?
2. Finding 4's fix (`superseding`, `restore_superseded_import_publication_intent`): after abort, restart or a second retry, is exactly one committed intent live, with its files held, and no path that drops both?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS60/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-RECHECK-ISS60

## RESULT REV-CX-RECHECK-ISS60
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS60/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS60/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-RECHECK-ISS60 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS60/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
