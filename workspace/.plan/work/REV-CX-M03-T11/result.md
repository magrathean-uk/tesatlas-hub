## RESULT REV-CX-M03-T11
status: done
summary: verdict: changes-required
  reviewed: 6d5ecdd
  Independent Codex review complete. One blocking finding remains open at efd3c48.
changes: none
verification: PASS - git diff --check; strict name-policy, provenance and own-code checks. No builds or tests run.
risks: Read-only sandbox prevented writing .plan/work/REV-CX-M03-T11/findings.md and progress.md; findings supplied inline.
questions_for_g: none

### Findings

1. **Blocking - a refused v79 store can be changed first.** At `src/storage/db/migrations.rs:34`, the seam guard runs after `credential_schema_rung`. For a supported older v79 store lacking `keyring_exposure`, that earlier call commits `ALTER TABLE` at `src/storage/db/credential_migration.rs:806`. If the store contains pre-seam collected rows, the subsequent guard refuses it after its schema has changed. This violates the explicit unchanged-on-refusal requirement. The relevant code remains unchanged at `efd3c48`.
   
   **Smallest fix:** extend the early refusal check at `src/storage/db/migrations.rs:8` to cover both v78 and v79 before credential repair, retaining the transactional guard.
   
   **Regression test:** create a populated v79 fixture without `keyring_exposure`, add an uncatalogued materialised row, and attempt migration twice. Both attempts must return `PreSeamCollectedRows`, with version, schema and every row unchanged.

The v80 transaction otherwise groups the guard, both tables and version update correctly. ID helper bounds are correct; allocator wiring belongs to T12. The previous binary rejects v80 through its maximum-version admission before persistent configuration.

Directory and encrypted backups retain both tables through whole-catalogue copies; restore preserves them or migrates v79. Packs deliberately omit these Hub-only tables, which is safe for client history delivery.

No suspicious copying, adaptation or upstream attribution was found in the diff. TeslaMate source was not opened.
