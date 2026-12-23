## RESULT CHK-M01-parts
status: done
summary: E, K, S and M all exited 0 in the night window (00:18 to 00:30 UTC). Every focused test passed at its expected count, and every fence audit has 0 open hits. Admission hashes matched before each part. Receipt has one row per part.
changes: `.plan/work/CHK-M01-parts/receipt.md`, `.plan/work/CHK-M01-parts/driver.sh`, `driver.log`, `part-status.txt`, and the `E/K/S/M.attempt1.out` logs. Runner logs are under `M2-prep/part-check-logs/`. Nothing in the lab, mirrors or `hub/` was edited, and nothing was committed.
verification: `part-check.sh E` pass (10/10, 0 open). `part-check.sh K` pass (9/9, 0 open). `part-check.sh S` pass (29/29 and 2/2, 0 open). `part-check.sh M` pass (20/20 and 4/4, 0 open). `test -s receipt.md` pass.
risks: K's 1s wall time means cargo reused an existing build. The test log shows `9 passed`, so the count is real, but K did not rebuild from source in this run. The dispositions file is pinned by hash, and it now clears all E, K, S and M hits, so the audit-only FAIL state in `part-checklist.md` is out of date and needs updating.
questions_for_g: none

### Findings
| Part | Exit | Focused tests (expected / passed) | Audit (dispositioned / open) | Run directory | Wall |
|---|---|---|---|---|---|
| E | 0 | 10 / 10 | 74 / 0 | `E-20261109T001820Z-64414` | 115 s |
| K | 0 | 9 / 9 | 21 / 0 | `K-20261109T002015Z-69570` | 1 s |
| S | 0 | 29 / 29 and 2 / 2 | 7,783 / 0 | `S-20261109T002016Z-69773` | 102 s |
| M | 0 | 20 / 20 and 4 / 4 | 1,337 / 0 | `M-20261109T002158Z-83848` | 508 s |
