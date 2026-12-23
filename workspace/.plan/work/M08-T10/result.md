## RESULT M08-T10
status: done
summary: I rebased the branch onto main and fixed the three lead rulings from REV2-CX-M08-T10, each with a regression test. Finding 11 was left out of this round, as the lead ruled.
- Finding 4 (the remaining part) is fixed. `serving-check` now reads the `/readyz` reason. Only `ready` or a closed-window `collector_absent` (reported as `between_windows`) counts as serving. Every other reason is refused and named in the error that Import History and Pair a phone show. The Swift check accepts only those two readiness values.
- N1 is fixed. A successful Stop Hub durably removes the import's restart record; if it cannot be removed, Stop reports that. A record is trusted only when it is an owner-only file with schema 1, a known phase, this app's config path and a valid transaction UUID. An untrusted record starts and stops nothing and shows a diagnostic. A record is reported retired only when its removal succeeded.
- N2, with findings 7 and 9, is fixed. `lan-tls` holds one exclusive lock (`.config-writer.lock`, beside the config) from its first read of the config to publication, waiting at most 30 seconds. A second setup therefore cannot remove a live setup's identity files or replace its config after the comparison.
changes: src/application/main/pairing.rs, src/application/main/tests.rs, macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift, macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift, docs/operations/beta-side-by-side.md (commits 64f0fbd, f0fe220, f753e90)
verification: hub@f753e90, this Mac, run through hostload `--strict --wait 14400` under run-job (job-4, .done exit=0). The first launch (job-3) was stopped while still waiting for a slot (exit 143, nothing ran), and job-4 replaced it.
- PASS: the criteria verify command: `cargo check --locked --tests && scripts/test-macos-appkit-focused.sh HubControllerTests && scripts/test-macos-appkit-focused.sh HubDiagnosticsPresentationTests` (VERIFY_EXIT 0, both AppKit runs PASS).
- PASS: the focused Rust tests (`cargo test --locked --bin teslatlas-hub -- lan_tls default_pairing_presentation pairing_ serving_ launchctl_pid`), 29 passed. These include the new serving_answer_refuses_every_readiness_failure_but_a_closed_window and lan_tls_overlapping_setups_end_with_a_valid_referenced_identity.
- New Swift tests passed in that run: testAnExplicitStopAfterAnUnconfirmedImportRestartKeepsHubStoppedAtTheNextLaunch, testAnUntrustedImportRecoveryRecordStartsNothingAndIsReported (7 cases: malformed, legacy, foreign config, another schema, unknown phase, no transaction, group-readable) and testOnlyAReadyOrBetweenWindowsServingReportConfirmsTheHub.
- Negative case: with the lock call removed, the overlap test fails with "panicked at src/application/main/tests.rs:2856:9: the second setup waits for the writer lock". The lock was restored afterwards.
- Lint: ARCHITECTURE.md has no lint entry. rustfmt was applied to pairing.rs; `git diff --check` is clean. verify-repository-layout, verify-provenance and verify-name-policy --strict all exit 0.
- No Keychain, live service, network or pairing run. Details are in .plan/work/M08-T10/evidence.md.
risks:
- Stop Hub now reports a failure when it cannot remove the import record, even though the service itself stopped.
- A recovery record written before this change counts as untrusted: launch shows a diagnostic and asks for Start Hub or Stop Hub instead of starting Hub automatically.
- Finding 11 is still open, as ruled: HUB-IMPORT-CONFIG-FORMS goes to BACKLOG.
questions_for_g: none
