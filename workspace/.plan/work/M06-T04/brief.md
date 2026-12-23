# Brief M06-T04 - Add Back up now, schedule settings and the device list to the Mac app

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T04-mac-app-backup-devices`, branched from `task/M06-T03-backup-schedule`. Criteria: the block "### M06-T04" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Your branch starts from M06-T03 at 763ea64: the service has a [backup] configuration section, a timer, and a forwarded backup-now verb (notes: /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T03/notes.md and result.md). Its result names a gap you may close in the service, in the smallest way: there is no read-only verb for the backup state (last good generation, next run, running, blocked and why), so add one forwarded read-only status verb in src/runtime/operator and src/runtime/backup_schedule if the app needs it, and list those files. backup-now blocks until the run ends and the CLI forwarding timeout is 180 s; the app must show a run that is still going, not a failure. The recovery password is kept in an owner-only file the service reads; the app never stores it in preferences or logs. When refused credentials block backups, show the service's message, which names purge-refused-credentials; offer no purge button. The app style to follow is the Service details and status work of M04-T03 (HubDiagnosticsPresentation.swift, ServiceDetailsWindowController.swift on main). The localisation test fixes the string key count; do what M02-T08 and M04-T03 did and say which lines are English only. AppKit rules: no window activation, no test window in front, built-in screen only. Neutral wording. Use a new job folder name for every run; never delete or reuse one. Commit in small steps. Bulk testing (DEC-081): the block's focused verify once at the end under run-job --timeout 2400 with the job folder on the 4TB outside any repository, and record the executed test count; cargo check --locked --tests if you touched the service. Use HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; leave no job running. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T04

## RESULT M06-T04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
