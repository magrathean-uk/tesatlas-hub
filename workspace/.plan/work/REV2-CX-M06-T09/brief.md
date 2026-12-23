# Brief REV2-CX-M06-T09 - independent review of M06-T16 at 6d456ce

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `6d456ce` (branch `task/M06-T16-restore-rekeys-physical-state`). Review `git diff 07c87b9...6d456ce` only.
- Criteria: the block "### M06-T16" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 6d456ce: confirmation run  cargo test --locked --lib -- m06_t16 --test-threads 3  on the pre-fix logic: fail, 3 of 3 as intended.  cargo check --locked --tests : pass, no warnings. verify-repository-layout.py, verify-provenance.py, verify-name-policy.py --strict, git diff --check: pass. Block verify on 6d456ce,  cargo test --locked --lib restore_revocation && cargo test --locked --lib data_recovery : pass (9 passed; 85 passed, 1 ignored). The coordinator should run the full  cargo test --locked --lib  suite for the batch.. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: RE-CHECK, not a new review. You (Codex) reviewed M06-T09 at 2a69435 and asked for changes: your review is /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/result.md (three blocking findings on physical sync state). The repair is task M06-T16 by a Claude author, two commits on its own branch from 07c87b9: the code is NOT in this checkout; read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T16 (branch task/M06-T16-restore-rekeys-physical-state, head 6d456ce) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 07c87b9...6d456ce`. Read the block M06-T16 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md and hub/.plan/work/M06-T16/result.md, notes.md (with its list of covered tables) and evidence.md. Judge ONLY whether this diff closes each of your three findings and whether it breaks anything it touches; open no new classes of findings on unchanged code (list those under "For the backlog"). Per finding: closed or open, file and line. Weigh the author's choices: (1) admissions are re-signed with the same claims and packs, their receipt ids change because they hash the manifest including its cursor: are all references to the old receipt ids updated in the same transaction, and does an App holding an old receipt id get a clear signed answer rather than a 503 or a silent mismatch; (2) the 1.4 delta transitions are deleted instead of re-signed, so the adjacent retained base gets a signed 409 rebase_required: is that the existing documented fallback, is it reached for every old base, and can nothing else still point at the deleted rows; (3) the current snapshot's prepared month is rebuilt from its own rows and signed by the new key, older snapshots' prepared months deleted as never served: is that last claim true for every route that serves prepared receipts or packs; (4) everything happens inside the one staging transaction before publication, so an interruption leaves the old tree or the complete new one; (5) the three new tests failed on 07c87b9 and pass on 6d456ce by the author's run: would they still catch a regression; (6) unreferenced old packs stay until the existing pack repair: harmless or not. End with verdict approve or changes-required..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T09/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T09/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 6d456ce`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M06-T09

## RESULT REV2-CX-M06-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M06-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
