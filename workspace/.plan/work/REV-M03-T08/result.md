## RESULT REV-M03-T08
status: done
summary: verdict: changes-required
  reviewed: 0770ea5
  Three blocking findings. Review completed; findings supplied inline under the read-only fallback.
changes: none
verification: PASS - frozen git diff/show/grep inspection; no builds or tests run. Optional Python cross-check could not start because the shell required a temporary write.
risks: findings.md and progress.md could not be written under the session sandbox; catalogue conclusions assess the recorded delta against the pinned contract.
questions_for_g: none

### Findings

1. **Blocking - the new pin invalidates previously published artefacts.** `src/import/source_db/schema.rs:54` and `:59` replace constants also used by `src/sync/updates_delivery.rs:2307` and `src/sync/hub_pack/sqlite_verification.rs:391`. Genuine earlier witnesses carry the old hash, 105 migrations and the old maximum, so accepting their revision string does not preserve compatibility. Successor publication validates the existing pair at `src/sync/updates_delivery.rs:1691`, so re-importing cannot simply replace it. Required fix: distinguish current source admission from verification of historical artefacts, validating each historical revision against its matching reviewed hash/count/version tuple. Preserve the new-only source pin and verify upgrade from an earlier published store.

2. **Blocking - CLI report tests require more than the two label changes.** `src/application/main/n1_cli_report_tests.rs:78` compares the complete report with `macos/TeslatlasHubApp/TeslatlasHubAppTests/Fixtures/source-check-recognised.json:1`, which retains the old revision, migration bounds and label. The failure-report comparison at `src/application/main/n1_cli_report_tests.rs:101` likewise uses old revision/count/maximum values. The synthetic snapshot at `:13` and `:57` still uses 105. Required fix: update both shared fixtures, synthetic counts and label assertions at `:80` and `:91` together, then verify both report paths.

3. **Blocking - the release contract remains inconsistent across CLI and app.** `src/application/main/source_check.rs:32` still reports 4.2.0; `:53`, `:101`, `:169` and `:178` identify the old schema. `src/application/main/migration.rs:222`, `dispatch.rs:624`, `src/runtime/operator/cli.rs:511` and `docs/releases/migration.md:26` also retain old evidence or guidance. Crucially, `macos/TeslatlasHubApp/TeslatlasHubApp/HubSourceCheckResult.swift:72` accepts success only with the old reason code and required version. Updating the CLI alone would disable app imports. Required fix: update the producer, app parser, fixtures, import guidance and affected localisations together; verify that a successful new-set report enables import and an old-set refusal gives actionable guidance.

The exact-set validator requires strict ordering, count, maximum and SHA-256 within the read-only snapshot; no admission bypass was found. Enum validation requires identical labels in identical order, and settings decoding uses text labels. The delta reasoning reveals no further importer-facing mismatch against the pinned contract, subject to the recorded catalogue limitation. No apparent copied/adapted code or added foreign attribution marker was found in the diff. No TeslaMate source or migration files were opened.
