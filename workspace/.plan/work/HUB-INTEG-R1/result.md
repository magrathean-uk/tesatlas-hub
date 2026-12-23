## RESULT HUB-INTEG-R1
status: done
summary: <reviewed auth fix> merged (4bd680fc). 25 PRs merged with --no-ff in batches 2, 3, 4, 5 as batches.md orders them; final head e8079c17; dropped none; no fix commits needed.
The 303-on-299 and 295-on-291 conflicts were test-only: both PRs added a new test at the same place, and the source changes merged cleanly. Both tests were kept, and both pairs' regressions plus their whole test modules pass.
Each batch's quick gate (campaign gate.sh quick, Gitleaks omitted as in the campaign baseline) passed everything except the expected baseline SDK typecheck exit 2 and SDK tests exit 1. The merged PRs' named tests passed, as did the 283 Home Assistant floor and the 289 ConfigTests.
Two runs were discarded and re-run: one launcher was killed at the session's 10-minute limit (exit 143), and one gate hit the shared build lock (exit 75). Details: hub/.plan/work/HUB-INTEG-R1/integ.md
changes: merge commits only (resolved conflicts in src/storage/db/v2_lineage_rebase.rs and src/import/source_db/physical_delta_compare/statement_measurement_tests.rs); hub/.plan/work/HUB-INTEG-R1/integ.md, progress.md; untracked links protocol/.venv and sdk-typescript/node_modules to the main checkout
verification: b2-gate-r2 at c1ab07f5 passed (8 focused tests ok; Home Assistant coordinator tests 17 passed, floor 369 passed, 2 skipped); b3-gate-r2 at 5fd02737 passed (22 focused ok); b4-gate at 221c140a passed (23 focused ok, protocol probe 10 OK); b5-gate at e8079c17 passed (289 ConfigTests 2 OK). Every gate also showed the baseline SDK typecheck 2 and tests 1. Job folders are under /Volumes/4TB/dev/work/jobs/tesatlas/HUB-INTEG-R1/
risks: The quick gate's cargo check is not --all-targets; clippy --all-targets compiles every target and passed. No full suite was run, as the brief asked; the night suite should cover it before main. The untracked sdk-typescript/node_modules link shows in git status; never stage it.
questions_for_g: none
