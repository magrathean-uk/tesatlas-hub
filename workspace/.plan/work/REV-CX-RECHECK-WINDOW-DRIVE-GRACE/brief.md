# Brief REV-CX-RECHECK-WINDOW-DRIVE-GRACE - one bounded re-check of the drive grace repair (last review round)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/WINDOW-DRIVE-GRACE-wdg frozen at 95aa3a2e; the repair is `git diff 1da0d422..95aa3a2e`. Original findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WINDOW-DRIVE-GRACE/findings.md. Lead rulings the repair followed: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE-r2.md (finding 6, `observe`, is out of scope on purpose). Author design and table: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

Task: for each of the seven findings say CLOSED or OPEN with file and line, judged against the rulings. Then report only new P1 or P2 defects the repair introduced. No style, no P3, one pass. Judge explicitly: (1) with no grace in the grant, or a grace of 0, collection stops at the signed end exactly as on main 4173bbbd, including a run or stream started before the end; (2) a held request or stream permit can never collect past the grace end or more than 60 s past the last confirmation; (3) the recorded qualifying drive, not any other drive, ends the grace, also after a restart; (4) the journal written before the gate acts cannot resume a grace whose end was already observed.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-RECHECK-WINDOW-DRIVE-GRACE

## RESULT REV-CX-RECHECK-WINDOW-DRIVE-GRACE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-RECHECK-WINDOW-DRIVE-GRACE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
