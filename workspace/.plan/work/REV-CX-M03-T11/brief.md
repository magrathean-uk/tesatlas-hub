# Brief REV-CX-M03-T11 - independent review of M03-T11 at 6d5ecdd

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `6d5ecdd` (branch `task/M03-T11-schema-v80-seam`). Review `git diff a732b0b...6d5ecdd` only.
- Criteria: the block "### M03-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: the whole library suite passed on the stack tip efd3c48 (3451 passed, 0 failed, 114 ignored); this task's focused tests passed at its own tip. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip 6d5ecdd is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M03-T11: read files there. The diff is `git -C /Users/owner/dev/source/teslatlas-service/hub diff a732b0b...6d5ecdd`; later states are reachable with `git -C /Users/owner/dev/source/teslatlas-service/hub show <sha>:<path>`. Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on a Claude seat, and same-vendor checks have passed, so this is the owed independent review of a risk:high task: say so first. Read the task's own report at /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T11/result.md, the design /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, and DEC-099, DEC-103, DEC-105 and DEC-107 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md (DEC-107: open security choices follow TeslaMate's documented level, so report real faults, not extra hardening). Own-code rule (DEC-070): never open TeslaMate's source; its database schema and documented behaviour are fair inputs. Review the diff a732b0b..6d5ecdd. The stack continues above this task up to task/M03-T05-incremental-import efd3c48: before reporting a finding, look whether it is already closed at that tip and say so. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix, and the test that would catch it. Judge: schema v80 (the Hub id range 2^30 to 2^31-1, import_seam_links, collection_coverage): the migration from the previous schema on a store that already holds data is all-or-nothing and safe to repeat after a crash; no collected id can collide with an imported id below 2^30; existing rows are untouched; an older binary meeting a v80 store refuses clearly instead of writing; backups, restore and packs carry the new tables or leave them out on purpose (say which and whether that is safe). The task was repaired once: judge the final state..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 6d5ecdd`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T11

## RESULT REV-CX-M03-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
