# Brief M02-T10 - Operator commands behind the window authority, round 2: close the eight review findings

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T10-operator-window-authority`, branched from `main`. Criteria: the block "### M02-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at aac92c4. Fix the eight blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T10/result.md exactly as each 'Fix' says. In order of weight: (1) a second window or a restart must be able to collect: keep one service-lifetime credential vault and share it, or release and reacquire both production capabilities safely after closure; test two windows in one service lifetime with the production flags, not the cfg(test) reset. (3) The issuer cannot be replaced by an unsigned trust document through the socket: bootstrap is owner-authorised and a rotation is signed by the pinned issuer; test that a same-user process with its own key cannot install it or open a window. (7) The CLI authenticates the admitted resident service before it reads any input and sends material only over that authenticated connection; test with an impostor listener on the socket path. (4) and (8) Restore and migrate take a stable shared lock before inspecting window state and hold it throughout, first use included, and restore admission is bound to the active host collection authority whatever configuration path is passed; test the race and the absent-configuration case. (5) Observation is supervised for its whole lifetime with the periodic clock checks, and Closing and handback complete after the collector lease is released. (6) The channel has an absolute request deadline, shutdown interrupts an active request, and the service refuses stdin sentinels and relative recovery paths. (2) Recovery has a service state that restores keys before any key is generated or data signed, then the API starts with the recovered key. Each finding gets a test that plays the reviewer's scenario and fails without the fix; name the eight in the RESULT. M02-T08 is changing the Mac app in parallel on top of aac92c4 and uses setup and window status: if a fix changes a command name, flag or the socket protocol the app must follow, list it at the top of the RESULT. Commit after each finding so nothing is lost. Bulk testing (DEC-081): cargo check --locked --tests while working; at the end, once, umask 022: cli_admission, collection_window and the binary target; no full library suite, no clippy. Use HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; long runs under run-job with the job folder outside the repository, none left running. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T10

## RESULT M02-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
