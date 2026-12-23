# Brief REV3-CX-M06-T17 - yes or no on the backup password repair at efee3b2

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `efee3b2` (branch `task/M06-T17-keychain-password-repair`, 13 commits on main da80b1d). It is the head you reviewed before, 6993f60, rebased onto main with no conflicts and no new commit (main gained M06-T19, which touched the backup Swift files, and M04-T09). Read with `git show`/`git grep` at that commit; do not check out or switch branches.
- Your earlier answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T17/findings.md` (CR-2 to CR-7 fixed; CR-1 code fixed but the cross-build product proof was not established; CR-8 new: a password the recovery commands cannot reproduce).
- New evidence for CR-1: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/evidence.md`, section "Run 6" (three builds 4e29495, 5315d02, efee3b2, each with source commit, sha256 of the app and of the bundled service, and `codesign -dvv`), the raw guest log `/Volumes/4TB/dev/jobs/teslatlas-service/m06t17-r6/guest-journey.log`, and the scripts `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/probe2/host-run6.sh` and `guest-hub6.sh`. Executing results at efee3b2: `cargo test --locked --lib backup_` 77 passed, 0 failed, 1 ignored; `scripts/test-macos-appkit-focused.sh BackupSettingsTests` pass.
- This is a re-check: judge only CR-1 and CR-8 and the rebase.

## Task
1. CR-1: does the Run 6 evidence now bind each executable to its source commit and show the hand-off across builds (a password saved by the stably signed 5315d02 build read by the efee3b2 build with no prompt; the old ad-hoc 4e29495 build showing text that exists only in its source)? Say exactly what is still unproven, if anything, and whether it blocks.
2. CR-8: is it fixed at efee3b2 (store and app save path refuse a new password ending in CR or LF; legacy items still read), with path:line evidence?
3. The rebase: did combining with M06-T19 lose or break either side in the backup Swift files (truthful completion, Finder metadata; service-owned password item, app hand-off)? Compare `git range-diff 4e29495..6993f60 da80b1d..efee3b2` or read the files at efee3b2.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T17/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`; do not run `codesign`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: efee3b2`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV3-CX-M06-T17

## RESULT REV3-CX-M06-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M06-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV3-CX-M06-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
