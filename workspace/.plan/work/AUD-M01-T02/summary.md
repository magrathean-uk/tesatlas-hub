# V1 fence audit, rounds 0 to 5 (coordinator, audit-only, 9 November 2026 05:46 GMT)

- Logs: six Codex rollouts of the V1 writer sessions copied to `LAB/v7/G2-4/M2-prep/part-V1/audit/m2v1g/`; hashes in `.plan/work/M01-T02/audit-rollouts-r0-r5.sha256`.
- Run: `PART_CHECK_AUDIT_ONLY=1 part-check.sh V1`; run directory `part-check-logs/V1-20261109T054620Z-32866/`; result FAIL (expected: no V1 dispositions yet).
- Totals: real 3,142, unverifiable 39, dispositioned 0. Every real hit is the workspace-path word; no fenced module name occurs.
- Workspace paths touched, all ruled classes:
  - the workspace root as cwd (placement, DEC-020 item 3): 1,534 plain plus 1,042 resolved-cwd forms;
  - the lock wrapper `scripts/dev/with-heavy-build-lock.sh` (infrastructure, DEC-019): 272;
  - the writer's own work dir `.plan/work/M01-T02` (infrastructure, DEC-019): 250;
  - `.plan/DECISIONS.md`, which the brief tells the writer to read: 7.
- No read of `hub/`, `app/`, another task's work dir or any other workspace path. Unverifiable records are python `open(p)` and `open(w+...)` on the own work dir, `printf` name expansion, a grep of the lab writer log, and Codex `clock.sleep` items.
- Next: at V1's final round, a classification task writes `dispositions/V1.json` with exact (log sha256, record, token, kind) entries and merges it into `part-check-dispositions.json`; then `part-check.sh V1` runs in full.
