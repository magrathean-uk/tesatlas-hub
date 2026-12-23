## RESULT FIX-UPGRADE-RO2b
status: done
summary: The test failure was caused by the test setup, not RO2: the lane's temp folder under /private/tmp has group wheel (gid 0), which the stage owner check (src/import/source_db/stage.rs:1593) refuses. Named test, five runs per head: eb7d7e4c and 6e81ab76 each fail 5 of 5 with group wheel and pass 5 of 5 with group staff. Acceptance on eb7d7e4c passes with a staff-group temp folder. Evidence is in .plan/work/FIX-UPGRADE-RO2/notes.md; the RO2b-base worktree is removed.
changes: none (no code change, nothing to commit; notes appended outside the repository)
verification: check --all-targets pass; clippy --all-targets -D warnings pass; test --lib setup_marker 2, store_opening 1, migration 98, upgrade_start_checks 5, start_preflight 12 pass, service_cli 0 tests (start_preflight covers that code); layout, provenance, own-code and name-policy gates pass
risks: lane scripts that make a temp folder under /private/tmp without chgrp staff will keep failing stage tests
questions_for_g: none
