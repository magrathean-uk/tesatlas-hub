# Brief GATE-hub-quick - run the Hub local gate (quick) once at the hub head

## Context
- Working directory: the private workspace checkout, in place; the Hub checkout is `hub/` inside it.
- Gate: `hub/scripts/gate.sh` (M00-T09): `quick` runs layout, provenance, name policy, gitleaks, cargo check, clippy, compute tests, protocol `tools/check` and the SDK checks under the heavy-build lock with the workspace environment.
- The lab memory watchdog is pid 17633. It is not yours: never start, stop or signal it.
- Call the lock wrapper with the command straight after it (`scripts/dev/with-heavy-build-lock.sh COMMAND ARGS...`), never `-- COMMAND` (DEC-009). Exit 75 means another build holds the lock. If it prints `HOLD`, stop and report blocked with the pid from the lock record; never kill anything or clear the lock.

## Task
1. `date -u`, `uptime`, `ps -o pid,stat -p 17633`: the watchdog absent or not in state S or R, stop and report blocked.
2. If `hub/sdk-typescript/node_modules` is missing, install it once with the pinned Node and npm the gate uses (see `docs/development/ENVIRONMENT.md` in the workspace) and record the command.
3. Run `scripts/gate.sh quick` once from `hub/`, in the foreground with the Bash tool timeout at its maximum; full output to a log under `$CLEAN_DEV_BUILDS/teslatlas-GATE-hub-quick/`.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/GATE-hub-quick/receipt.md`: hub sha, start and end time (GMT), each check's line with its exit code, and for every failing check the failing items by path (from the log tails only) and the log path.

## Constraints
- Measure only: edit, fix, format or delete nothing in `hub/` or the workspace except `/Users/owner/dev/source/teslatlas-service/.plan/work/GATE-hub-quick/receipt.md` and the node_modules install; no git command that writes; never unset or override a routed variable, not even for a diagnostic run.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/GATE-hub-quick/receipt.md` passes; the RESULT block (60 lines max) lists every check with its exit code and the failing items in short.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT GATE-hub-quick

## RESULT GATE-hub-quick
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/GATE-hub-quick/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
