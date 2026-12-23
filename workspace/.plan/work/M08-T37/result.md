## RESULT M08-T37
status: done
summary: A 5xx, 408, 429 or any non-4xx status after a send, and the rate-limited error, now report the unknown outcome ("may have been sent") with the audit receipt. Other 4xx statuses and `result: false` stay "rejected".
summary: New 504 test after a Flash Lights send passes. Fix committed as 611c43d2 on task/M08-T37-t37. The lane run, including the four gates, passed on that tree.
changes: src/collection/collector/fleet_setup.rs, src/collection/collector/tests/credential_integration.rs, src/collection/collector/tests/runtime_and_setup.rs, docs/guides/cli.md; notes in .plan/work/M08-T37/notes.md
verification: cargo check --all-targets pass; cargo clippy --locked --all-targets -D warnings pass; lib `dec246 p3bf2_ cs_p3_resident resident_control_socket m09_t19` 53 passed, 1 ignored; new 504 test 1 passed; lib `owner_api` 55 passed; bin `dec246 fleet_` 12 passed; `--test cli_admission` 19 passed; layout, provenance, name-policy --strict and own-code gates pass. Run through the lane job in .plan/work/M08-T37/job-9 using verify-r6.sh; no Tesla traffic; no cargo fmt.
risks: Any non-4xx status, including a 3xx redirect, is now treated as possibly sent (the safe direction); no review of this fix was requested.
questions_for_g: none
