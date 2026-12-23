# Brief M02-T19 - Initialise the window issuer, store its key in 1Password and trust it

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T19-window-issuer-key`, branched from `main`. Criteria: the block "### M02-T19" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: This task is unlike a code task: it changes no tracked file, builds nothing and commits nothing; the brief's sentences about cargo check and tests do not apply. G is at the Mac now and has just done the six first-start clicks. Read the block M02-T19 twice, then /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/runbook.md sections 0 and 1, and ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/after-first-start.md and uninstall.md. Step 1, read-only: run the checks of after-first-start.md (the plist as installed, the service state, the listening addresses, loopback only, the non-secret fields of `status` and `window status`, preconditions P2, P3, P4, P7) and save their output as install/after-first-start-result.md. If the service is not running idle, a listener is not loopback, a window is open, or anything shows a sign-in or Tesla traffic: stop there, change nothing, report. Step 2: the one-time issuer set-up exactly as the runbook section 1 says. The key value is never printed, never echoed, never passed as an argument, never put in the environment of a command whose output you capture, and never written anywhere except the session scratch folder ($TMPDIR, mode 0600) and 1Password. Creating the item makes 1Password ask G once on screen: wait for it (up to five minutes), do not retry in a loop; if it is refused or times out, stop, leave the key file where it is in the session scratch, and report exactly where it is and what remains. Remove the local key copy only after the item reads back with the same sha256 (compare digests, never values). No window is issued or opened; no sign-in; no Hub subcommand beyond those the runbook section 1 names plus read-only status. Never answer a macOS or Keychain dialog. Never use pgrep -fl (pgrep -x only); never print process environments. Run the block's verify line last and report its outcome word for word.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T19

## RESULT M02-T19
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T19/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T19/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T19 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
