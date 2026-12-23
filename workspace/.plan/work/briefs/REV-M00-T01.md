# Brief {{TASK_ID}} - spot-check M00-T01 and settle its two open records

## Context
- Result under check (read only): `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T01/result.md`, a read-only investigation by a luna worker.
- Criteria: the block "### M00-T01" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`.
- Records root: `/Users/owner/dev/machine/records/teslatlas-service/development-20261107/`. Lab rulings: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/coordinator-rulings-m2prep-20261027.md` (M2P-216 and later).

## Task
1. Spot-check three facts from the result, one each for the V1 phase 5 run, the Source20 writer and the QD cycle, against the files it cites: confirmed or refuted, with path.
2. Settle what "33/43 gates" counts: where the 33 and the 43 are defined (start at M2P-216 and the bar list it cites), with `path:line`.
3. Settle the memory watchdog holder: `ps -o lstart=,command= -p 17633` (arguments only), the log path it names, and which records directory or job owns that log.
4. Look for the passover `TESLATLAS-DEV.md` by name, depth 3, under `~/Desktop` and `~/dev/machine/records`; give its path or "absent".

## Constraints
- Read-only: change, move or delete no file; signal, stop or start no process; no git command that writes.
- Never `ps -E` or `pgrep -f`; never print process environments, tokens or credentials.
- At most 15 shell commands; read large files by line range or `rg`.

## Done when
- The RESULT block (40 lines max) has the three spot-checks, the 33/43 definition with `path:line`, the watchdog owner with evidence and the passover location or "absent"; summary starts `verdict: approve` when the three spot-checks are confirmed, otherwise `verdict: changes-required`.
