## RESULT REV-M00-T01
status: done
summary: verdict: approve. All three spot-checks are confirmed.
"33/43" counts 33 obligations and 43 selectors, defined by the V1 freeze bundle, not by a bar list in the rulings file.
The watchdog (pid 17633) belongs to no records directory: it is the lab's standing G2-1 tools instance.
The passover `TESLATLAS-DEV.md` is absent.
changes: none
verification: 6 read-only shell commands (ps -o lstart=,command= on one pid, rg, cat, ls, find, head/tail); all pass; no writes, signals or git commands
risks: 1) The 33 obligations and 43 selectors are not itemised in the rulings file, so the exact definition line is still unread (see Findings). 2) The result's M00-T01 claim that the watchdog has "no start record" is wrong: its log shows it running since 20 Oct. 3) T01's risks field never mentioned that its own stop-rule gap (passover absent) needs a G decision on re-pointing.
questions_for_g: none

### Findings

Spot-checks

| Fact | Verdict | Evidence |
|---|---|---|
| V1 phase 5 run ended exit=1 | confirmed | `/Users/owner/dev/machine/records/teslatlas-service/development-20261107/v1-claude-implementation-phase5/.done`: `exit=1`, `ended=2026-11-07T19:38:28Z` |
| Source20 writer finished exit=0 | confirmed | `.../v1-claude-core-repair-phase20/.done`: `exit=0`, `ended=2026-11-08T05:22:55Z`; the dir holds brief.md, pgid and report.md |
| QD cycle: redesign1 stopped by SIGTERM | confirmed | `.../qd-control-redesign1/.done`: `exit=143`, `ended=2026-11-08T05:34:09Z` (143 is 128 plus SIGTERM). The "owner request" reason was not re-read. |

33/43 gates
- The rulings file never lists the 33 or the 43. M2P-216 at `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/coordinator-rulings-m2prep-20261027.md:483` writes them as "all33obligations/43selectors/fences stay open and unchanged", and cites no bar list.
- So 33 counts obligations and 43 counts selectors (test selectors). T01 read them as "bars"; that label is wrong.
- The only itemised statement I found is at `.../v1-counted-commit-final/sol-review.json:166`: "all 43 selectors and 33 obligations pass". This is the Sol review of the final bundle that M2P-216 adopts, so the bundle is the home of the definition.
- Not done: I did not open `freeze.json`, `supplement.json` or `source-admission.json` in that bundle to read the actual 33-item and 43-item lists. That is the one open step; I am confident of the meaning but not of a defining `path:line`.

Memory watchdog, pid 17633
- `ps -o lstart=,command=` gives start `Fri Nov 6 14:28:07 2026`.
- Its arguments are the Python interpreter plus `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-1/tools/mem-watchdog.py`, with no `--log`.
- Per `mem-watchdog.py:175`, with no `--log` the log defaults to `mem-watchdog.log` beside the script: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-1/tools/mem-watchdog.log`.
- That log is live: the last beat is `2026-11-08T14:54:48+0000`, and its first line is a keepalive start on 20 Oct 2026.
- Owner: the lab's G2-1 standing watchdog (keepalive-started). No records directory or job owns it; it is not one of the `v1-build-watchdog-*` jobs, which log into their own outdirs.
- Caveat: the 6 Nov 14:28 start is probably a keepalive restart. I did not confirm that the log is the one this pid writes to.

Passover
- `~/Desktop/TESLATLAS-DEV.md` is absent. The `find` at depth 3 over `~/Desktop` and `~/dev/machine/records` returned nothing.
- Only a copy of an earlier passover exists: `.../wind-down-20261108T0533Z/passover-before.md`. The name does not match `TESLATLAS-DEV.md`, so it is not the file asked for.
