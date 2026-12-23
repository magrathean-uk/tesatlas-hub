# Brief REV-M02-T17 - independent review of M02-T17 at b4614bc

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `b4614bc` (branch `task/M02-T17-sign-in-unconfirmed`). Review `git diff 481f912...b4614bc` only.
- Criteria: the block "### M02-T17" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests passed once on b4614bc. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Two commits on top of 481f912: a docs-only correction of docs/operations/collection-windows.md (1946ec8) and M02-T17 (b4614bc, Mac app only). Correctness only: (1) M02-T17: when setup ends with control_channel_failed or the app's command timeout, the app shows its own 'not confirmed, may be stored' line, refreshes status, holds no grant, never advances onboarding, and logs nothing of the code or verifier; does any other failure get wrongly mapped to 'unconfirmed' (a real refusal must still read as a refusal), and does a genuine success or a failed discovery still behave as before; (2) trace the status refresh to the stored pair: does a stored own pair really show the account as connected after the refresh (the author says yes with no change needed: confirm with path:line); (3) the author's risk 2: after an unconfirmed outcome that came from a resumed retry, the old grant and the retry button stay: can that re-send a grant the service already consumed, and is the result harmful or just a clean refusal; (4) the new line in 56 locales: sample eight across scripts for meaning and intact escapes; (5) the docs commit: is every statement true of the code at this commit (40 s lapse, handback by 55 s, no Tesla traffic after handback, a local write under way may finish, the setup reply waits for it). Read-only; run no builds or suites..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T17/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T17/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b4614bc`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T17

## RESULT REV-M02-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M02-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
