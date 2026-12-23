# Brief REV-CX-B3-STORAGE - Tier A review of three storage changes

## Context
- Hub repository /Users/owner/dev/source/teslatlas-service/hub. Three branches, each one change on main 2012bb8b, frozen:
  - task/M08-T29-t29 at f5ebb657 (storage-census and --reclaim: deletes files it judges unneeded). Acceptance "### M08-T29" in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T29/notes.md.
  - task/M08-T31-t31 at 0ff73aef (updates-only no-op answered from the stored signed pack; legacy packs digest-checked before serving). Acceptance "### M08-T31", same file; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T31/notes.md.
  - task/M06-T21-t21 at 8f36afd4 (encrypted backup space budget and scratch placement). Acceptance "### M06-T21" in the M06 milestone file under /Users/owner/dev/source/teslatlas-service/.plan/milestones/; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T21/notes.md.
- Read with git show, git diff 2012bb8b..<commit>, git grep. Do not check out, switch branches or build (no cargo).

## Task
Correctness and fence only, no style. Above all: can --reclaim delete anything still referenced, in use, pinned by a backup, inside a retention or download grace, or outside the store; can it run without the lock and gate? Can a damaged or mismatched pack be served, or a stale no-op answer be given for changed content? Can a backup write scratch inside the data folder or destination, exceed the budget, or leave the store in a worse state when refused? Report each defect once with file, line and a concrete failure. One pass only.

## Output
/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-B3-STORAGE/findings.md: per change, verdict approve or changes required, then the findings.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-B3-STORAGE

## RESULT REV-CX-B3-STORAGE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-B3-STORAGE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-B3-STORAGE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-B3-STORAGE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
