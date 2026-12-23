# Brief REV2-CX-M06-T08 - independent review of M06-T14 at 543c512

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `543c512` (branch `task/M06-T14-recovery-commands-repair`). Review `git diff 07c87b9...543c512` only.
- Criteria: the block "### M06-T14" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 543c512: cargo check --locked --tests: pass. Verify  cargo test --locked --lib data_recovery && cargo test --locked --bin teslatlas-hub backup  (3 test threads, hostload slot, heavy-build lock) on 543c512: pass; lib 95 passed, 0 failed, 1 pre-existing ignored; bin 8 passed. verify-repository-layout, verify-provenance and verify-name-policy --strict: pass. Coordinator to run the full lib and bin suites for the batch.. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: RE-CHECK, not a new review. You (Codex) reviewed M06-T08 at 21edb34 and asked for changes: your review is /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/result.md (six findings). The repair is task M06-T14 by a Claude author, two commits on top of the stack: the code is NOT in this checkout; read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T14 (branch task/M06-T14-recovery-commands-repair, head 543c512) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 07c87b9...543c512`. Read the block M06-T14 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md and /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T14/result.md, notes.md and evidence.md. Judge ONLY whether this diff closes each of your six findings, and whether it breaks anything it touches; open no new classes of findings on code this diff does not change (list such things under "For the backlog"). Per finding say closed or open, with file and line. Points to weigh: finding 1 is closed on the recovery side only here (a first stdin line `#pw-file` selects a lossless mode); the scheduled producer's own validation is another task (M06-T17), so judge only that every password the schedule accepts today can be given to verify and restore; say whether a real password that begins with `#pw-file` or the default one-line mode's refusal of trailing input can lock an owner out. Findings 2 and 4: the destination is opened without following a final link and the checks bind to the opened directory, with owner-only access by mode and ACL for the shipped `backup`; the scheduled run keeps the older no-foreign-write rule on purpose (the app's folder chooser makes 0755 folders): say whether that leaves your finding open for the shipped command or only for the schedule. Findings 3, 5, 6: the terminal prompt, the overlong line, the open pipe, echo restored on signals. The author says the seam tests in tests/m06_t14_seams.rs cannot be built on the old code and that the old ancestor race had no hook: say whether the tests that exist would fail without the fix. The author added no CLI switch. End with verdict approve or changes-required..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 543c512`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M06-T08

## RESULT REV2-CX-M06-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M06-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
