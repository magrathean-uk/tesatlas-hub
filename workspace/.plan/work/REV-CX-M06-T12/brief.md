# Brief REV-CX-M06-T12 - independent review of M06-T12 at fba52bd

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `fba52bd` (branch `task/M06-T12-backup-password-keychain`). Review `git diff bfa0f08...fba52bd` only.
- Criteria: the block "### M06-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on fba52bd:  cargo check --locked --tests --lib  pass;  swiftc -typecheck  of the app and test sources pass (0 errors, deprecation warnings only); layout, provenance and  verify-name-policy.py --strict  gates pass. The block verify ran once on fba52bd under hostload and the heavy-build lock:  cargo test --locked --lib backup_schedule  passed 20 of 20, and  scripts/test-macos-appkit-focused.sh BackupSettingsTests  PASS (xcodebuild exit 0; no result bundle was requested, so it printed no per-case count). The user keychain search list was identical before and after the run. No dependency, notic. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You are the other-vendor reviewer (Codex); the author is a Claude model and no review of these commits has been done: say so first. The code is NOT in this checkout: read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T12 (branch task/M06-T12-backup-password-keychain, head fba52bd) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff bfa0f08...fba52bd` (three commits). Read the block M06-T12 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md and /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T12/result.md with its notes. This is risk:high (the unattended backup password on the Mac). Judge: (a) the Keychain item: who can read it (only the app and its bundled service, by what identity: path, signature or designated requirement), what happens after an app update or a re-signed build, and whether any other process running as the same user can read it without a prompt; (b) the service never shows a prompt, never blocks a scheduled run waiting for one, and refuses with `backup_password_unavailable` in every failure (locked keychain, missing item, access denied, item altered), with nothing of the password in logs, errors, arguments or the environment; (c) moving an old password file into the Keychain: the order of write, read-back and removal, so a crash at any point never loses the only copy and never leaves both without saying so; the file is not followed through a link, and the ACL refusal added in 36ce1b9 is right and tested; (d) the configured `backup.password_file` path is kept as the item's account while no file exists there: can a file later created at that path by another account change which password is used; (e) the deprecated SecAccess and SecTrustedApplication calls: any behaviour that is wrong on current macOS as opposed to merely deprecated; (f) non-Mac builds are unchanged and still compile; the tests would fail without the change and none was weakened. For each finding: file and line, why it is a fault, the smallest fix. List every defect class now; a re-check will judge only the repair..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T12/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T12/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: fba52bd`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M06-T12

## RESULT REV-CX-M06-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M06-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
