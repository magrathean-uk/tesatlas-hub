# Brief REV-CX-RECHECK-ISS98-109 - one bounded re-check of the #98/#109 repair (last review round)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/ISS98-109 frozen at 2d14fd51; the repair is `git diff 1a37f16c..2d14fd51` (15 commits; one moves the pack stream helpers unchanged into src/api/server/pack_stream.rs). Original findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/findings.md. Lead rulings the repair followed: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/ISS98-109-r2.md (current-head access unchanged by design; byte caps 1 GiB per device and 4 GiB per store, no lease beyond them). Author table: the end of /Users/owner/dev/source/teslatlas-service/.plan/work/ISS98-109/notes.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

Task: for each of the eleven findings say CLOSED or OPEN with file and line, judged against the rulings. Then report only new P1 or P2 defects the repair introduced. No style, no P3, one pass. Judge explicitly: (1) the head-binding of offers (a head that moves before the lease is written leases nothing; bootstrap picks again once, other routes answer 503) cannot leave a device with a signed offer for an object it cannot fetch; (2) the author's stated risk that a lease deleted on an observed expiry lets reclaim unlink the object before the usual one-hour grace: can that unlink an object a current head or another live lease still needs?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS98-109/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-RECHECK-ISS98-109

## RESULT REV-CX-RECHECK-ISS98-109
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS98-109/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS98-109/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-RECHECK-ISS98-109 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS98-109/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
