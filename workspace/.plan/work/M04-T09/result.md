## RESULT M04-T09
status: blocked
summary: worker returned no RESULT block (exit 137)
cause: infrastructure (worker exit 137)
kept: task/M04-T09-startup-fence is 1 commits ahead of main, 4 uncommitted paths; last commit b9d9f09 fix(credential): fence every later startup transaction, incl
next: finish with one short run on the same branch (--var REVIEW="continue from the branch state; do not restart"); a rerun after an infrastructure failure is not a review round
progress: 4 lines from the worker's progress.md
  Round 2 (REV3-CX-M04-T05): Phase B fences each removal (src/auth/credential_migration.rs); three routed collector regressions added; fixtures begin_fixture_rota
  Fail-before: A (Phase B) and C (keyring) fail as expected (negative-r2.txt). B needed both rotation fences removed; rerun in negative-run-r3.sh.
  verify-r2.txt is invalid: the scratch build shared target/ and left mutated artefacts; r3 touches sources first.
  Next: wait for final-r3.done, read negative-r3.txt, verify-r3.txt, clippy-r3.txt, then RESULT.
details: .plan/work/M04-T09/output.md
