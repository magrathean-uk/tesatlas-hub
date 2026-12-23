# Brief REV-CX-ISS60 - Tier A review of issue #60 (coherent restart after import)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/BATCH-A1-a1 frozen at 4c6c8754, base main 8c673064 (one commit). Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md, the row for #60 and section "#60 - coherent restart after import". Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md ("#60 - what was built"). Issue #106 was not implemented in this commit and is out of scope.
Read with git show, git diff 8c673064..4c6c8754, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style. One pass. Report each defect once with file, line and a concrete failure. Questions that matter most:
1. Crash boundaries: for a kill at each durable step (capture written, intent recorded, import commit, kept adoption rename, head publication, intent cleared), does the next start finish or cleanly refuse, never serving a physical head older than the committed import and never losing the capture it needs? Is every resume step idempotent?
2. Same transaction: is the older head really marked out of date in the commit transaction for every import commit path, and does an aborted import leave no intent behind?
3. Interaction with the storage work that lands just before this: the reclaim on branch task/STORAGE-T2-st2 at 5c30476e (src/storage/db/catalogue_maintenance.rs, physical_v3_admission.rs kept references). Can `storage-census --reclaim`, pack garbage collection or backup selection delete or omit files under `packs/import-publication/` or a capture mid-adoption while an intent is pending?
4. The author's stated risk: a backup restored while a publication is unfinished leaves the 1.4 head refused until the next import. After the takeover from the source there are no further imports. Is that state reachable then, and is it permanent? Say what the smallest fix is if so.
5. Stores with no revision recorded (every installed store today): unchanged behaviour on upgrade, first hand-back and first import?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md with verdict approve or changes required, findings ordered P1 to P3.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-ISS60

## RESULT REV-CX-ISS60
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-ISS60 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
