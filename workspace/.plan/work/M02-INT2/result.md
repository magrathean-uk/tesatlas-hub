## RESULT M02-INT2
status: done
summary: Merged M02-T10, M06-T02, M06-T07 and M04-T03 (which contains M02-T08) with merge commits; the final commit is 4faacea and the branch is clean.
summary: Only the M06-T07 merge conflicted (encrypted_backup.rs); `backup_runs` now matches the pin table: created by migration, emptied at seal, never exported.
summary: The Mac app now handles the service's credential-recovery state and three new refusal codes. Every command and flag it uses matches the merged CLI unchanged.
summary: Lib 3306 passed, 1 failed (test side, fixed, re-run passed), 114 ignored; bin 130 passed, 2 ignored; cli_admission 7 passed; AppKit 730 run (729 passed, 1 skipped), CollectionStatusTests 17 passed.
summary: No product fault found. Details: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT2/notes.md
changes: src/storage/data_recovery/encrypted_backup.rs (conflict resolved, clear_pack_pins also empties backup_runs); src/storage/data_recovery/encrypted_backup/retention.rs (table creation moved to the migration, run_table_present); src/storage/db/migrations.rs (backup_runs created beside backup_pack_pins); src/storage/data_recovery.rs (comment); macos/.../HubController.swift, HubDiagnosticsPresentation.swift; tests: macos/.../HubControllerTests.swift, HubDiagnosticsPresentationTests.swift, src/storage/db/tests/g2_4_m1.rs
verification: cargo check --locked --tests pass (7331dfd); lib on fc90964: 3306 passed, 1 failed, 114 ignored; m1_t3_floor_fixture_rows_survive_to_head re-run on 4faacea pass; bin --test-threads=3: 130 passed, 2 ignored; cli_admission: 7 passed; scripts/test-macos-appkit.sh PASS: 730 run, 729 passed, 1 skipped (HubTestDisplayGuardTests.testTheRunLoopSweepMovesAWindowThatLandedOnAnotherDisplay); all with umask 022 under run-job (/Volumes/4TB/dev/jobs/hub-M02-INT2-*); layout, provenance, name-policy --strict and own-code pass on 4faacea; logs in /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT2/logs/
risks: The app's Fleet setup still runs setup-fleet, which the CLI refuses with provider_parked (true before this batch; onboarding still offers Fleet).
risks: In the recovery state serve does not start the API, so the app's readiness checks see a Hub that is not ready; only the window status row and sign-in explain why.
risks: The new app messages are English only, because the localisation test fixes the key count at 613.
questions_for_g: none
### Findings
Conflicts (encrypted_backup.rs, all in 7331dfd):
- Import block: kept round 2's AdmittedDirectory and M06-T07's EncryptedScratch; dropped VolumeTrust (only round 1's removed helpers used it).
- Pin table: kept M06-T07's schema-created table and clear_pack_pins; data_recovery.rs auto-merged to clear_pack_pins, which would have exported backup_runs. So clear_pack_pins also empties backup_runs, the migration creates backup_runs, and retention::record_run no longer creates it on first use.
- Removed partials: round 1's remove_stale_partials, authenticate_file and remove_authenticated stay out; round 2's retention module replaces them, and M06-T07's scratch path is kept.
Mac app changes (fc90964):
- Sign-in reads credentialRecoveryPending from window status and refuses credential_recovery_pending before setup.
- Sign-in shows plain messages for credential_recovery_pending, service_unauthenticated and control_channel_busy.
- The Status window row has two new states: waiting for credential recovery, and a control channel that is not this Hub (service_unauthenticated).
- Unchanged and checked: status, doctor, serve, preflight --history-only, source-check, migrate, setup with its stdin, control, window status fields and close reasons.
Tests changed:
- HubControllerTests.testOwnerSignInMapsTheServiceRefusals: two cases added.
- New: HubControllerTests.testOwnerSignInWaitsForCredentialRecoveryBeforeSetup; CollectionStatusTests.testCredentialRecoveryPendingIsShownInsteadOfAPlainClosedWindow and testAnUnauthenticatedControlChannelIsNotTakenForTheHub.
- g2_4_m1::m1_t3_floor_fixture_rows_survive_to_head now expects backup_pack_pins and backup_runs among the added tables (4faacea).
Product faults: none.
