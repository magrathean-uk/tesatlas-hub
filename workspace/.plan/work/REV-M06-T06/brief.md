# Brief REV-M06-T06 - independent review of M06-T06 at cf4b2e6

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `cf4b2e6` (branch `main`). Review `git diff cf4b2e6...cf4b2e6` only.
- Criteria: the block "### M06-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on cf4b2e6, each suite once: library 3376 passed, 0 failed, 114 ignored; binary 132 passed, 2 ignored; cli_admission 8; delivery_restart 8; AppKit 748 passed on 194ab09 (the Mac app is unchanged since). You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: This is the milestone's Tier A review (secrets and crypto), not a diff review: the diff named above is empty by design. Review the backup feature as it stands on hub main at cf4b2e6: the backup operation (M06-T01), backup authenticity and secrets (M06-T02), the schedule (M06-T03) and the Mac app backup and device screens (M06-T04); find their files with git log --oneline --grep=M06 main and the blocks M06-T01 to M06-T04 in the milestone file; the product decision is the Backups decision in /Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md. Two earlier reviews required changes before these tasks landed and the repaired state was never re-reviewed: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T01/result.md (three blocking findings, at c43530f) and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T02/result.md (six blocking findings, at 6c29dc1). First judge each of those nine findings closed or open at cf4b2e6 with path:line. Then review the whole for: key and password handling (derivation, storage, zeroing, never logged or printed), authenticity (a tampered, truncated, replayed or downgraded bundle is refused before any byte is restored), what a bundle contains (the Hub's own credential pair: is it encrypted, is TeslaMate's token never included), restore onto a fresh host with bundle and password only, rotation and scheduled backups (no partial bundle left as valid, behaviour on volumes without ownership stays as decided), and the device list and revoke paths. Verdict approve, or numbered gaps each blocking or non-blocking with path:line and the required fix. Read-only; run no builds or suites..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: cf4b2e6`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M06-T06

## RESULT REV-M06-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M06-T06 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
