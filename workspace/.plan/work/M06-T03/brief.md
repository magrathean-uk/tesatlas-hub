# Brief M06-T03 - Add backup scheduling, configuration and the CLI trigger to the service

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T03-backup-schedule`, branched from `task/M05-T05-deprecated-aliases`. Criteria: the block "### M06-T03" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Your branch starts from M05-T05 at 3502a81 (which holds the purge command's first round). The block was written before M02-T10: the clap tree and the forwarded operator commands now live in src/runtime/operator (cli.rs, authority.rs, channel.rs), so add the Back up now verb there as a forwarded command and list the files you touched outside the block's list. A repair of the control channel (the service authenticating the requesting peer) is being written in parallel in channel.rs and authority.rs; keep your edits there to adding one command. The backup operation to call is src/storage/data_recovery (M06-T01, M06-T02, M06-T07; notes under /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T0*/notes.md): the password never goes into configuration or a log, a run is refused while refused credentials block backups (the refusal names purge-refused-credentials), and on a destination that does not enforce ownership rotation keeps every generation. Use a new job folder name for every run; never delete or reuse one. Commit in small steps. Bulk testing (DEC-081): cargo check --locked --tests while working; the block's verify once at the end, umask 022, under run-job with the job folder on the 4TB outside any repository; no full suite, no clippy. Use HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; leave no job running. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T03

## RESULT M06-T03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
