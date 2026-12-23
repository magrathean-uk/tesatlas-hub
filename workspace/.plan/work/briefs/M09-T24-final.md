# M09-T24 final - two test fixes the lead rules after Codex's second answer

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T24). Continue on `task/M09-T24-fleet-refusal-lines` (bc027bf5). Codex's second answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T24/findings.md`. Make exactly these two changes, test files only:

1. `tests/cli_admission.rs` (about line 1563): restore drift detection. After all line assertions pass, compare the generated document with the checked-in fixture. If they differ, write the new document (so a deliberate update can be committed) and then fail with a message that names the fixture and says to commit it. An unchanged fixture passes and writes nothing.
2. `src/application/main/fleet_cli_tests.rs` (vault list, about lines 53-55): add every code `CredentialStoreError::code` defines in `src/auth/credential_vault.rs` that the list lacks, at least `credential_store_unavailable`, `durability_unavailable` and `secrets_backup_exclusion_failed`. Read the codes from that function; name in your notes any you added.

Verify in one lane entry: `cargo test --locked --test cli_admission`, the unit test `every_fleet_refusal_code_is_reported_as_its_bare_contract_line`, Clippy `-D warnings`, the four gates. No app tests needed (no app file changes). Commit with pathspecs; update `notes.md`.
