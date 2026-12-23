## RESULT M01-T05
status: partial
summary: Admission checks pass; strict name policy fails two count entries, and tracked-only provenance awaits staging.
E 5, K 4, S 39, M 21; 66 unique admitted files plus provenance-manifest.json.
Manifest SHA-256 is 51a56eb6a31e7b89d6e2a98256d2aaaacdb0b0a684ceccdee7ef2cf6002e93c3.
Four commit SHAs unavailable: commits delegated to dispatch. Cargo check skipped as instructed.
changes: Existing changes preserved across these 67 paths; no new edits made:
Cargo.lock; Cargo.toml
provenance-manifest.json; src/application/main/cli.rs
src/application/main/migration.rs; src/application/main/tests.rs
src/auth/credential_envelope.rs; src/auth/credential_envelope/tests.rs
src/auth/credential_keys.rs; src/auth/credential_keys/tests.rs
src/auth/credential_migration.rs; src/auth/credential_migration/tests.rs
src/auth/credential_migration/tests/cases_b.rs; src/auth/credential_recovery.rs
src/auth/credential_recovery/tests.rs; src/auth/credential_recovery/tests/g24_m2_recovery.rs
src/auth/credentials.rs; src/auth/credentials/refresh_tests.rs
src/auth/legacy_auth/state_tests.rs; src/auth/mod.rs
src/platform/private_directory.rs; src/runtime/diagnostics.rs
src/storage/data_recovery.rs; src/storage/data_recovery/tests.rs
src/storage/db.rs; src/storage/db/auth_state.rs
src/storage/db/catalogue_helpers.rs; src/storage/db/catalogue_maintenance.rs
src/storage/db/catalogue_models.rs; src/storage/db/collector_state.rs
src/storage/db/credential_migration.rs; src/storage/db/credential_migration/conversion.rs
src/storage/db/credential_migration/readers.rs; src/storage/db/credential_pairs.rs
src/storage/db/domain_models.rs; src/storage/db/errors.rs
src/storage/db/identity_and_audit.rs; src/storage/db/maintenance.rs
src/storage/db/migrations.rs; src/storage/db/readiness.rs
src/storage/db/schema_floor.sql; src/storage/db/store_opening.rs
src/storage/db/tests/address_lookup_cache.rs; src/storage/db/tests/auth_state.rs
src/storage/db/tests/catalogue_and_pairing.rs; src/storage/db/tests/collector_state.rs
src/storage/db/tests/database_and_migrations.rs; src/storage/db/tests/g24_m1_suffix.rs
src/storage/db/tests/g24_m2_s.rs; src/storage/db/tests/g24_m2_s/migration_addition.rs
src/storage/db/tests/g24_m2_s/migration_addition/atomic.rs; src/storage/db/tests/g24_m2_s/migration_addition/cleanup.rs
src/storage/db/tests/g24_m2_s/migration_addition/readers.rs; src/storage/db/tests/g24_m2_s/migration_addition/snapshot_admission.rs
src/storage/db/tests/g2_4_m1.rs; src/storage/db/tests/legacy_attempt_close.rs
src/storage/db/tests/r3_fix_round.rs; tests/fixtures/catalogue-floor.sqlite
tests/fixtures/catalogue-residue.sqlite; tests/fixtures/credential-pre-upgrade-vectors.json
tests/fixtures/data-backup/BACKUP_COMPLETE; tests/fixtures/data-backup/backup-v4.json
tests/fixtures/data-backup/data/hub.sqlite; tests/fixtures/recovery-flags-1.bin
tests/fixtures/recovery-flags-2.bin; tests/fixtures/recovery-flags-4.bin
tests/fixtures/recovery-flags-7.bin
verification: Accepted-round union comparison PASS; shasum -a 256 -c PASS in MIR and final working tree, 66/66.
verify-repository-layout.py PASS; prospective full-tree provenance PASS, including all 29 new paths.
verify-provenance.py FAIL because new paths are unstaged; verify-name-policy.py --strict FAIL, two count mismatches.
git diff --check FAIL, copied trailing whitespace preserved.
risks: Three admitted SQLite fixtures are Git-ignored and need dispatch handling; name-policy failures remain unresolved; compilation awaits coordinator verification.
questions_for_g: none
dispatch: commit of the worker's 64 changed paths failed (pre-commit: gitleaks flagged the staged diff; commit refused.   see: gitleaks git --pre-commit --staged --redact --no-banner   (remove the secret, or unstage the file)); changes left uncommitted in /Volumes/4TB/dev/worktrees/hub/M01-T05
