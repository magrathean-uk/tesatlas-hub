# Brief REV2-CX-M06-T10 - independent review of M06-T15 at 1280db9

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `1280db9` (branch `task/M06-T15-catalogues-staging-retention-repair`). Review `git diff 543c512...1280db9` only.
- Criteria: the block "### M06-T15" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 0867e95 and 1280db9: cargo check --locked --tests: pass, no warnings. Focused run 1 on 7f970dd: 24 failed, from one cause: restores opened SQLite through /.vol paths, which the store's canonicalize rejects. Fixed in 0867e95. Focused run 2 on 0867e95 ( cargo test --locked --lib data_recovery -- --test-threads 3 , <owner-mac>, hostload slot, heavy-build lock): pass, 112 passed, 1 ignored (was already ignored), 1041 s. verify-repository-layout, verify-provenance, verify-name-policy --strict: pass. Coordinator should run the full lib and bin suites for the bat. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: RE-CHECK, not a new review. You (Codex) reviewed M06-T10 at 1e08acf and M06-T11 at 07c87b9 and asked for changes: your reviews are /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/result.md (four findings) and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T11/result.md (six findings); your re-check /Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/result.md left finding 6 open (a signal during terminal-mode activation), which was carried into this task by ruling (DEC-124). The repair is task M06-T15 by a Claude author, four commits on top of M06-T14 (543c512): the code is NOT in this checkout; read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T15 (branch task/M06-T15-catalogues-staging-retention-repair, head 1280db9) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 543c512...1280db9`. Read the block M06-T15 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md and hub/.plan/work/M06-T15/result.md, notes.md and evidence.md. Judge ONLY whether this diff closes each of those eleven findings (T10 1-4, T11 1-6, T08 6) and whether it breaks anything it touches; open no new classes on unchanged code (list them under "For the backlog"). Per finding: closed or open, file and line. Weigh: the new streamed directory format backup-v5.json for plaintext backups above 4,096 members (older backups still restore; v4 still written below the threshold; a v5 bundle cannot be confused with v4 or exploited by crafted counts); restore through held directory descriptors and a held container, while the SQLite steps still open the staging tree by path (the author's stated residual: a same-user swap and swap-back inside one SQLite step is not detected; say whether that leaves T11 finding 2 open); rotation re-checking kept generations before each unlink; the sweep that claims abandoned staging including the earlier naming; cancellation reaching read-back and rotation; the restore lock held until the stty child exits. The author says the catalogue check in src/storage/db/** and cursor_reissue.rs still hold history-sized collections and are outside this block: say whether T10 finding 1 is closed for the files this block owns. Several tests fail on 543c512 only by reasoning: say whether the tests that exist would catch a regression. End with verdict approve or changes-required..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T10/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T10/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1280db9`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M06-T10

## RESULT REV2-CX-M06-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M06-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
