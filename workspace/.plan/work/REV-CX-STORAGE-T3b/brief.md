# Brief REV-CX-STORAGE-T3b - Tier A review of the takeover publication lane

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STORAGE-T3b-t3b frozen at 76e1f4d6. The work under review is `git diff 5358a27c..76e1f4d6` (5358a27c is the tip of the already reviewed STORAGE-T3a, merged in; commits 63424ea2, 6d4cef5d, 76e1f4d6). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/STORAGE-T3b.md. Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md section 3. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md (entry point, the invariant and its refusal, known limits, what the next task must call).
Read with git show, git diff, git grep. Do not check out, switch branches or build.

What it is: after the takeover from the source database the raw import stage will be deleted (a later task), and `publish_takeover_lane` must then build the phone-facing 2.2 physical head and delta from the frozen base packs plus the Hub's own rows. Nothing in production calls it yet. Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Equivalence: for the same store state, where can the lane's head differ from the head the existing raw-stage path would publish? The author lists one: the raw path's tidying of the Hub's own rows at a hand-back (a Hub child outside coverage removed, a Hub session widened to hold its child) is not applied. Is that difference visible to a phone or the App, and is the lane's result wrong? If so name the smallest fix.
2. The invariant (`ImportedRowsNotFinal`): is it sound (when it passes, the frozen imported rows really are what the raw path would produce) and can ordinary life after the takeover make it refuse for ever: new windows, drives and charges after the freeze, a Hub session that starts within the 60 s seam slack of an in-reach session, a correction or deletion of a Hub row, a month rollover, a restart? State exactly what the caller must guarantee at freeze time so the lane cannot be left permanently withheld.
3. No double application: across repeated lane publications are imported rows digest-identical to the frozen ones, Hub rows neither duplicated nor lost, and repeated root rows deduplicated exactly?
4. Crash and resume: a kill at each step (plan record, publication intent, issue #60 revision stamp, head publication) resumes to one coherent head; the early answer cannot serve a head planned for other inputs.
5. Frozen pack handling: authenticated decode, row and byte limits, a damaged or missing pack refuses with nothing published; the owned stage under `imports/.staging` is bounded and cleaned up, and an abandoned one is reclaimable.
6. Fence: no read of the raw stage, kept archive or source session files on any path, also while those files still exist.
7. The author's limit (b): a payload-only edit of an inherited source-id session is not detected. Reachable in production, and with what effect?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3b/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-STORAGE-T3b

## RESULT REV-CX-STORAGE-T3b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-STORAGE-T3b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
