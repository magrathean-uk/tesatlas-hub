# Brief REV2-CX-M06-T17 - yes or no on the M06-T17 repair at 4547b4a

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `4547b4a` (branch `task/M06-T17-keychain-password-repair`). The repair is `git diff 4e29495..4547b4a` (99516b3, 5315d02 and a test update); read with `git show`/`git grep`; no checkout.
- Your Tier A review at 4e29495: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T17/findings.md` (CR-1 to CR-7). Writer notes: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T17/notes.md`. Guest proof log (macos27 guest: the 4e29495 build stores, the new build reads and replaces, ad-hoc refused, no SecurityAgent anywhere): `/Volumes/4TB/dev/jobs/teslatlas-service/m06t17-r4b/guest-proof.log`.
- DEC-131: the one yes-or-no round after the repair.

## Task
1. For CR-1 to CR-7: fixed or not, with path:line evidence; the signing step in `scripts/build-macos-app.sh` and `project.yml` (identity, team <apple-team-id>, identifier, verification); any new blocking regression in the secrets scope.
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T17/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes, network or keychain access.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 4547b4a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M06-T17

## RESULT REV2-CX-M06-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M06-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
