# Brief M00-T03 - run the full Hub suite once in the night window

## Context
- Working directory: the private workspace checkout, in place; the Hub checkout is `hub/` inside it.
- Criteria: the block "### M00-T03" under "## Acceptance criteria" in `.plan/milestones/M00-foundation.md`.
- Wrappers and limits: `docs/development/ENVIRONMENT.md` (`scripts/dev/run.sh`, `scripts/dev/with-heavy-build-lock.sh`) and the workspace `AGENTS.md` sections "Lab and storage" and "Clean development (mandatory)".
- Call the lock wrapper with the command straight after it (`scripts/dev/with-heavy-build-lock.sh COMMAND ARGS...`), never `-- COMMAND` (DEC-009). Exit 75 means another build holds the lock. If it prints `HOLD`, stop and report blocked with the pid from the lock record; never kill anything or clear the lock.
- The lab memory watchdog is pid 17633. It is not yours: never start, stop or signal it.

## Task
1. `date -u`: start only between 23:00 and 07:00 GMT; outside it, stop and report blocked. Then `uptime` and `ps -o pid,stat -p 17633`: the watchdog absent or not in state S or R, stop and report blocked.
2. Run `cargo test --locked` once in `hub/` under the heavy-build lock, through the wrappers, at nice 12 with the night-window job and test-thread limits from those documents (by-day limits when they name no night limit). Run it in the foreground with the Bash tool timeout set to its maximum.
3. At most one rerun, only for a failure that looks environmental (lock, timeout, resource), and only if it can start before 07:00 GMT.
4. Full output goes to a log file under `$CLEAN_DEV_BUILDS/teslatlas-M00-T03/`, never into a repository; read only what you need to name failing tests.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T03/receipt.md`: the hub sha (`git -C hub rev-parse HEAD`), start and end time in GMT, the exact command, exit code, wall time, test totals (passed, failed, ignored), every failing test by crate and full test name, the rerun if any, and the log file path.

## Constraints
- Measure only: edit, fix, format or delete nothing in `hub/` or the workspace except `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T03/receipt.md`; no git command that writes.
- Never set CARGO_TARGET_DIR, UV_CACHE_DIR or npm_config_cache by hand; never print process environments or secrets.
- One cargo process at a time.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M00-T03/receipt.md` passes and the receipt has the totals and every failing test.
- The RESULT block (80 lines max) gives the totals, the failing tests in short and the wall time.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M00-T03

## RESULT M00-T03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
