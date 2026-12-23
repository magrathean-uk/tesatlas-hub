# Brief {{TASK_ID}} - run the Hub local gate (quick) once at the hub head

## Context
- Working directory: the private workspace checkout, in place; the Hub checkout is `hub/` inside it.
- Gate: `hub/scripts/gate.sh` (M00-T09): `quick` runs layout, provenance, name policy, gitleaks, cargo check, clippy, compute tests, protocol `tools/check` and the SDK checks under the heavy-build lock with the workspace environment.
- The lab memory watchdog is pid 17633. It is not yours: never start, stop or signal it.
- Call the lock wrapper with the command straight after it (`scripts/dev/with-heavy-build-lock.sh COMMAND ARGS...`), never `-- COMMAND` (DEC-009). Exit 75 means another build holds the lock. If it prints `HOLD`, stop and report blocked with the pid from the lock record; never kill anything or clear the lock.

## Task
1. `date -u`, `uptime`, `ps -o pid,stat -p 17633`: the watchdog absent or not in state S or R, stop and report blocked.
2. If `hub/sdk-typescript/node_modules` is missing, install it once with the pinned Node and npm the gate uses (see `docs/development/ENVIRONMENT.md` in the workspace) and record the command.
3. Run `scripts/gate.sh quick` once from `hub/`, in the foreground with the Bash tool timeout at its maximum; full output to a log under `$CLEAN_DEV_BUILDS/teslatlas-GATE-hub-quick/`.
4. Write `{{WORK_DIR}}/receipt.md`: hub sha, start and end time (GMT), each check's line with its exit code, and for every failing check the failing items by path (from the log tails only) and the log path.

## Constraints
- Measure only: edit, fix, format or delete nothing in `hub/` or the workspace except `{{WORK_DIR}}/receipt.md` and the node_modules install; no git command that writes; never unset or override a routed variable, not even for a diagnostic run.

## Done when
- `test -s {{WORK_DIR}}/receipt.md` passes; the RESULT block (60 lines max) lists every check with its exit code and the failing items in short.
