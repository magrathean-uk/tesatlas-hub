# Brief REV-CX-WDG-B - Tier A review of the changed drive-grace approach

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/WINDOW-DRIVE-GRACE-wdg frozen at b054e8c4, base main 4173bbbd. Review the whole branch, `git diff 4173bbbd..b054e8c4`. After two review rounds the lead changed the approach (brief /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE-r3.md); the signed grant field, the canonical JSON and the issuer parts come from the first brief (/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE.md). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md. Earlier findings for context only (the approach they target is reverted): /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/findings.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

The window is the code-enforced authority for live collection: the Hub must never collect outside a window that G's issuer signed, plus at most the signed grace while the recorded drive stays open. Correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Bound: held request and stream permits keep the deadline they were granted. At the signed end, can anything be permitted before the controller's one fresh reading, or after it when the recorded drive is not open, the reading fails, the grant has no grace or a grace of 0? In the grace, can collection outlast the drive's end by more than one tick, or the grace end at all (clock jump, missed tick, a permit granted in the grace)?
2. Signature and compatibility: is the grace covered by the signature; does a grant without the field keep byte-identical canonical JSON and verify as before (grants 21 and 22 issued at 4173bbbd); does an older Hub refuse a grant carrying it?
3. Issuer: does the overlap check count the grace for every reservation, so two windows can never be open or in grace at once?
4. Journal and restart: is the end journalled before any refusal in every path; after a restart during or after the grace, is the journal adopted before the gap is measured, and does the window resume only as the brief rules?
5. Hand-back: does every close path (drive ended, failed reading, grace end, normal expiry) hand back to the actual close time with the coverage collected?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-WDG-B

## RESULT REV-CX-WDG-B
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-WDG-B -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
