## RESULT M03-T08
status: done
summary: All three REV-M03-T08 blocking findings are fixed, one commit each, on top of 0770ea5. The final commit is f1a80d8. (1) Source admission still accepts only the 4.4.0 set. Each reviewed set is now a tuple of revision, hash, count and newest migration. src/sync checks every witness, capture and pack against the tuple of the revision it records, so a store published under the 20260808090000 set still verifies and can publish a successor. An unknown revision or a mixed tuple is refused. (2) The shared report fixtures, the synthetic counts and the set labels are updated together, and both report paths are tested. (3) The CLI and the Mac app now both say release 4.4.0 and use the v4_4 reason codes. The app imports only from a 4.4.0 report. A source still on the earlier set is told to update to 4.4.0 first.
changes: src/import/source_db/schema.rs, src/import/source_db/schema/tests.rs, src/import/source_db/parity.rs, src/sync/updates_delivery.rs, src/sync/updates_delivery/tests.rs, src/sync/hub_pack.rs, src/sync/hub_pack/{writer,sqlite_v2_2,sqlite_writers,sqlite_verification}.rs, src/sync/hub_pack/tests/{schema22_core,schema22_contracts}.rs, src/application/main/{source_check,migration,dispatch,tests,n1_cli_report_tests}.rs, src/runtime/operator/cli.rs, macos/TeslatlasHubApp/TeslatlasHubApp/{HubSourceCheckResult,SourceDiscovery,SourceServerImporter,OnboardingWindowController,HubController,ImportSheetController}.swift, macos/TeslatlasHubApp/TeslatlasHubApp/Resources/en.lproj/Localizable.strings (English values only, no keys added or renamed), macos/TeslatlasHubApp/TeslatlasHubAppTests/Fixtures/source-check-{recognised,not-recognised}.json, macos/TeslatlasHubApp/TeslatlasHubAppTests/{SourceReportModelTests,OnboardingHubControllerTests,OnboardingWindowControllerTests,HubControllerTests,HubLifecycleOwnerSupport,SourceDiscoveryHarnessTests}.swift, docs/releases/migration.md, docs/releases/source-schema-compatibility.md. Commits: 8e4df44, 78d21ca, f1a80d8.
verification: cargo check --locked --tests: pass (exit 0) after each finding. One final run on f1a80d8 with umask 022, through hostload and the heavy-build lock (job folder /Volumes/4TB/dev/jobs/M03-T08-r2-verify-20261112T063222Z):
- cargo test --locked --lib -- source_db sync::updates_delivery sync::hub_pack --test-threads=3: pass, 370 passed, 7 ignored (need PostgreSQL).
- cargo test --locked --bin teslatlas-hub -- n1_cli_report source_check_ --test-threads=3: pass, 17 passed.
- verify-repository-layout, verify-provenance and verify-name-policy --strict: pass.
- xcrun swiftc -parse on the changed Swift files: pass (syntax only).
- Not run, per the brief: AppKit tests, full suite, clippy.
risks: The Swift changes have only been syntax-checked; the coordinator's AppKit run is the first real compile and test of them. Guided import now refuses source releases below 4.4 before connecting (it was 4.2), so 4.2.x and 4.3.x users must update first. The 10 strings keys below have new English values in en.lproj only; the other locales and the en-GB, en-AU and en-IN variants still say 4.2.0.
questions_for_g: none
### Findings
- Finding 1 tests:
  - sync::updates_delivery::tests::store_published_under_the_v4_2_set_verifies_and_publishes_a_current_successor
  - sync::updates_delivery::tests::unknown_source_revision_is_refused_for_captures_and_witnesses
  - sync::hub_pack::tests::schema_2_2_pack_verifies_against_the_reviewed_tuple_of_its_own_revision
  - import::source_db::schema::tests::reviewed_source_sets_keep_their_own_tuples_and_admission_stays_current
  - The legacy-witness case in production_capture_publishes_dynamic_exact_pair_and_reuses_exact_bytes now uses the witness's own tuple.
- Finding 2 tests:
  - tests::n1_cli_report_tests::source_check_reports_and_fixtures_name_the_current_reviewed_set
  - The updated source_check_reports_neutral_keys_and_schema_recognised and source_check_not_recognised_report_is_false_without_label
- Finding 3 tests:
  - tests::n1_cli_report_tests::source_check_names_release_4_4_0_and_guides_an_earlier_set_source
  - Swift: SourceReportModelTests.testOnlyTheCurrentReviewedSetEnablesImport, OnboardingHubControllerTests.testSourceCompatibilityParsingAcceptsOnlyAcknowledged44CompatibleSchema and SourceDiscoveryHarnessTests.testEarlierReviewedSetReleaseIsRefusedBeforeImport; these need the AppKit run.
- Acceptance lines from the block:
  - Accepted version, still-refused newer version and the preferred_range rename: round 1 schema and reader tests, run again in the final source_db filter.
  - Round 2 line: the finding tests above.
  - The live import-start check against 127.0.0.1:<port> was round 1 evidence and was not repeated.
- Keys needing translation (the English value changed from 4.2.0 to 4.4.0):
  - hub.HubController.1523.569
  - hub.HubController.1585.586
  - hub.HubController.1846.655
  - hub.ImportSheetController.17.1690
  - hub.ImportSheetController.9.1688
  - hub.OnboardingWindowController.1691.2113
  - hub.OnboardingWindowController.203.1858
  - hub.SourceServerImporter.747.2589
  - hub.SourceServerImporter.838.2672
  - hub.import.ackRelease
