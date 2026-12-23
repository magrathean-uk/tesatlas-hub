# Brief REV-CX-STORAGE-T1 - Tier A review of the compact kept archive

## Context
- Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STORAGE-T1-st1 frozen at 5924a944, base main 7354fb78. Two commits: 495149d4 (kept archive, record swap, hand-back/month-retry/legacy conversion) and 5924a944 (backup/restore of the archive).
- Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md sections 1, 2 and implementation item 1. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T1/notes.md.
- Read with git show, git diff 7354fb78..5924a944, git grep. Do not check out, switch branches or build (no cargo).

## Task
Correctness and fence only, no style. Above all: can the archive path ever lose or alter logical rows or the source binding (hand-back heads/deltas differing from the raw-stage path)? Can a crash at any point leave a half pair, a dangling catalogue reference, or delete the only valid base (raw or archive)? Is decoded content authenticated before the planner edits it, and are the decoded-size cap and free-space admission enforced on every decode? Can legacy raw bases be removed before a verified conversion commits? Do backup and restore carry, verify and refuse correctly, and can restore accept a mismatched or extra kept file? Does the no-op or served-head path decompress? Report each defect once with file, line and a concrete failure. One pass only.

## Output
/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T1/findings.md: verdict approve or changes required, then the findings (P1/P2/P3).


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-STORAGE-T1

## RESULT REV-CX-STORAGE-T1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-STORAGE-T1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T1/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
