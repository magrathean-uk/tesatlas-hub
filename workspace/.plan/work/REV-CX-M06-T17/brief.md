# Brief REV-CX-M06-T17 - Tier A review of the backup password Keychain line at 4e29495

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `4e29495` (branch `task/M06-T17-keychain-password-repair`, rebased on main f0d1703: M06-T12 3a53030, cef77d7, de0394f; M06-T13 76e4f23, 58cf355; M06-T17 21dd949, 35895a2, b67cc7d, 4e29495). Review `git diff f0d1703..4e29495`; read with `git show`/`git grep`; no checkout.
- Criteria: blocks "### M06-T12", "### M06-T13" and "### M06-T17" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-122, DEC-123 and DEC-156 in `.plan/DECISIONS.md`; your earlier reviews `.plan/work/REV-CX-M06-T12/result.md` (10 findings) and `.plan/work/REV-CX-M06-T13/result.md` (5 findings), and finding 1 of `.plan/work/REV-CX-M06-T08/result.md` (producer side). Writer notes: `hub/.plan/work/M06-T17/notes.md` section 7 and `evidence.md` "Run 3".

## Task
1. Tier A (secrets): for each earlier finding, fixed or not with path:line; then the new design: the `backup-password store|compare|status` verb takes the password on stdin only, never in argv, environment or logs; write-in-place then read-back; the stored password is never lost (replace commits before the old item goes; migration validates, reads back through the service and only then removes the verified file; the held-inode rename-aside on macOS); refusals and the ACL check; the app honours `password_source` and never rewrites a configured file source; no Keychain dialog can be raised by any path; tests use injected stores or the guest-only disposable keychain.
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T17/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes, network or keychain access.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 4e29495`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M06-T17

## RESULT REV-CX-M06-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M06-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
