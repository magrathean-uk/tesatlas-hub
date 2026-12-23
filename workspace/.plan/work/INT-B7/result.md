## RESULT INT-B7
status: done
summary: Merged task/M02-T16-owner-sign-in-wording (481f912) into batch 6 (cf4b2e6) with merge commit bfa0f08. No conflicts: the two sides changed no common file since 194ab09. Final commit is bfa0f08 and git status is clean. Every suite ran once on bfa0f08: lib 3392 passed, 0 failed, 114 ignored; bin 139 passed, 0 failed, 2 ignored; cli_admission 8 passed, 0 failed, 0 ignored; delivery_restart 8 passed, 0 failed, 0 ignored; AppKit 766 executed, 766 passed, 0 failed, 0 skipped.
changes: merge commit bfa0f08 only (90 files from the M02-T12 to M02-T16 stack); no conflict resolution, no test or product edit.
verification: on bfa0f08 the four gates pass (layout 2439 files, provenance, name policy strict 0 errors, own-code 0 hits: logs/gates.log); cargo check --locked --tests pass; lib, bin, cli_admission, delivery_restart and scripts/test-macos-appkit.sh pass, each under run-job in a new INT-B7-* folder in /Volumes/4TB/dev/jobs/teslatlas-service/, on the DEC-093 extra slot with umask 022. Logs, job folders and the AppKit xcresult summary and case list are in hub/.plan/work/INT-B7/logs/.
risks: CHK-M02-T13 finding 1 is still with G and will add a docs commit or a Rust task to this stack, so the suites need re-running after it lands. This is a pre-integration: nothing has landed.
questions_for_g: none
### Findings
- Conflicts: none. Batch 6 changed src/storage/db/** and src/import/source_db/**, and the stack changed src/auth/**, src/collection/**, src/api/owner_api.rs, src/storage/db/credential_pairs.rs, src/application/main/** and the Mac app. src/storage/db/maintenance.rs is unchanged on both sides.
- Tests changed: none.
- Product faults: none found.
- Counts against cf4b2e6: lib +16 passed and bin +7 passed come from the stack's new tests. AppKit went from 748 passed and 1 skipped (on 194ab09) to 766 passed. HubControllerTests (209), OnboardingWindowControllerTests (148) and HubLocalizationTests (9) all ran and passed.
- HubTestDisplayGuardTests.testTheRunLoopSweepMovesAWindowThatLandedOnAnotherDisplay passed instead of skipping. It skips only when no built-in display is online. Only the internal display was attached during this run, and the test itself is unchanged.
- lib.log has one extra "1 passed ... 3505 filtered out" line. It comes from a child-process test (sync::hub_pack staging_directory_creation_is_private_under_a_group_writable_umask), not from a second run.
