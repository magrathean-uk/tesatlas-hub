## RESULT M01-T01
status: done
summary: Wrote `part-checklist.md` (per part: mirror, focused tests with exact counts, fence-audit command, changed-lines mutant scope, review lens; then the retired QD artefacts and the evidence kept as-is) and `part-check.sh` (bash, `set -euo pipefail`, BSD only, no deletions, logs only under `part-check-logs/`).
A selection passes only with the exact expected test count, 0 failed and 0 ignored. Selecting no tests, or a different count, fails. Test output stays in log files; the console shows counts and the names of failed tests only.
Old writer logs contain fence hits from negated (exclusion) globs, the class already accepted under M2P-72(d). The runner passes a hit only when every fenced word in the full command is a negated glob. `fence-audit.py` prints only the last 300 characters of a command, so the runner re-reads full commands from the original log and checks its counts against the tool's.
The QD folder the rulings call `R/` is `~/dev/machine/records/teslatlas-service/development-20261107/`; the inventory had it as unknown.
Per part:
- E: `mirrors/m2demo`, lib `g24_m2_e::` = 10; accepted
- K: `mirrors/m2demo`, lib `g24_m2_k::` = 9; accepted
- S: `mirrors/m2demo`, lib `g24_m2_s::` = 29 plus `g24_m1_suffix::` = 2; accepted
- M: `mirrors/m2demo`, lib `g24_m2_m::` = 20 plus `g24_m2_recovery::` = 4; round 2 accepted (M2P-95, transferred M4); round 1 quarantined
- V1: `mirrors/m2v1g/hub` (created by M01-T02), lib `g24_m2_v1::` = 43 plus C5 tests t30, t32, t77, t87 = 4; not accepted
- V2: `mirrors/m2v2a/hub` lib `g24_m2_v2::` and `g24_m2_diagnostics::` = 23, and bin `g24_m2_cli::` = 29; `mirrors/m2v2b/hub` bin 8 `ct100_*` keys plus 1 control = 9, and feature `credential-relocation-fixture` 7 `fixture_*` keys = 7; provisional until rebased on V1
changes: `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh` (new, mode 755), `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md` (new), `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check-logs/` (calibration and check-run logs), `.plan/work/M01-T01/notes.md`
verification: brief verify (`test -s` checklist and `bash -n` runner) pass; `part-check.sh X` and no argument give the usage error, rc 2, pass; fence-audit-only runs (`PART_CHECK_AUDIT_ONLY=1`, no build): E, K, S, M, V2 clean (rc 0), V1 rc 1 as designed (no m2v1g writer logs yet), independence rc 0 with a note that no `ind-*` mirror exists; `part-check.sh V1` stops before any cargo start because the mirror is missing (rc 1), pass
risks: (1) The V2 test split and the feature name are provisional: `m2v2b/hub/Cargo.toml` today only has `interop-fixture`, so V2 fails loudly until M01-T04 confirms the names and the coordinator updates the table. (2) M01-T02 must copy its writer logs into `part-V1/audit/m2v1g/`, and M01-T04 into `part-V2/logs/rebase-*/`; with no logs there, V1 and V2 fail. (3) The allowance for exclusion-glob hits cannot tell an inclusion glob `'*/fenced/**'` from an exclusion glob; this matches the earlier rulings, but reviewers should still read the per-log audit output.
questions_for_g: none
