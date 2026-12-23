# Brief REV-CX-M06-T08 - independent review of M06-T08 at 21edb34

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `21edb34` (branch `task/M06-T08-encrypted-restore-commands`). Review `git diff bfa0f08...21edb34` only.
- Criteria: the block "### M06-T08" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 21edb34: base confirmation  cargo test --locked --bin teslatlas-hub backup_finding_2  at bfa0f08: fail as expected;  cargo check --locked --tests : pass; block verify  cargo test --locked --lib data_recovery && cargo test --locked --bin teslatlas-hub backup  on 21edb34: pass (lib 69 passed, 1 ignored; bin 5 passed); layout, provenance and name-policy --strict gates: pass. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You are the other-vendor reviewer (Codex); the author is a Claude model and no review of this commit has been done: say so first. The code is NOT in this checkout: read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T08 (branch task/M06-T08-encrypted-restore-commands, head 21edb34) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff bfa0f08...21edb34`. Read the block M06-T08 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md, /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T08/result.md, notes.md and evidence.md, and finding 2 in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/result.md, which this task answers. This is risk:high (backup secrets, restore of household data). Judge: (a) the shipped `backup`, `verify-backup` and `restore-data` verbs really use the encrypted bundle end to end, and a bundle the Hub's own scheduled backup wrote verifies and restores with them; (b) the password is never taken from an argument or the environment, never logged, never left in a file or in process listings, and the no-echo prompt and the one-line stdin path cannot be confused (a piped empty line, a trailing newline, a very long line, a non-UTF-8 line); (c) a plaintext directory is refused before the password is read unless the explicit switch is given, and the separate plaintext verb cannot be reached by accident or overwrite an existing backup; (d) a wrong password, a truncated or altered bundle, a bundle from a newer format, and an interrupted restore each fail closed and leave the live data and the existing backup untouched; the instance lock is held wherever the live store is read or replaced; (e) the output folder checks (existing, private, not a link, not inside the data folder) hold against a swapped link between check and write; (f) the tests would fail without the change and none was weakened. For each finding: file and line, why it is a fault, the smallest fix. List every defect class now; a re-check will judge only the repair..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 21edb34`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M06-T08

## RESULT REV-CX-M06-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M06-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
