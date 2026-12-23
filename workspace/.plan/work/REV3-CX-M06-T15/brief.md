# Brief REV3-CX-M06-T15 - independent review of M06-T15 at 17f7cf1

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `17f7cf1` (branch `task/M06-T15-catalogues-staging-retention-repair`). Review `git diff 1280db9...17f7cf1` only.
- Criteria: the block "### M06-T15" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 17f7cf1: cargo test --locked --lib data_recovery 116 passed, 0 failed, 1 ignored; cargo check --locked --tests pass; layout, provenance, name-policy strict pass. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: ONE QUESTION (ruling DEC-128 in .plan/DECISIONS.md), answer yes or no first: at 17f7cf1, does a backup or restore that fails because the volume fills part-way leave the previous good backup and the live data intact and report failure (an error, never success)? Check every path that writes during a run: the encrypted backup archive, the plaintext streamed backup (including the payload copy through the store's fs::copy in src/storage/db/maintenance.rs, which the author says was already safe and deletes the unpublished payload before returning the error), the restore of each member and the metadata, and retention or rotation if it can run after a failed publish. The fix is two commits on top of 1280db9 by the same Claude author: read them in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T15 and take `git -C /Users/owner/dev/source/teslatlas-service/hub diff 1280db9...17f7cf1`; read hub/.plan/work/M06-T15/result.md and the Round 2 sections of notes.md and evidence.md. Your earlier re-check is /Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T10/result.md (findings 2 and 11). Second, in one line: is finding 11 closed (the signal thread holds the prompt lock until the process ends)? Finding 11 and "running out of space as such" do not change the answer (the ruling decided that). Anything else goes under "For the backlog". The first line of your summary must be `verdict: approve` if the answer is yes or `verdict: changes-required` if it is no, and the next line `answer: yes` or `answer: no`..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T15/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T15/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 17f7cf1`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV3-CX-M06-T15

## RESULT REV3-CX-M06-T15
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T15/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T15/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV3-CX-M06-T15 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
