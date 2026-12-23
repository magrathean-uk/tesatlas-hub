## RESULT M09-T24
status: done
summary: `tests/cli_admission.rs` now compares the generated document with the checked-in fixture after all line assertions pass. If they differ, it rewrites the fixture and panics naming it, telling you to commit it. An unchanged fixture passes and writes nothing. The vault list in `src/application/main/fleet_cli_tests.rs` gained the 20 codes from `CredentialStoreError::code` that it lacked, including the three you named. Notes are in `.plan/work/M09-T24/notes.md`.
changes: tests/cli_admission.rs, src/application/main/fleet_cli_tests.rs
verification: `cargo test --locked --test cli_admission` pass (20 passed, fixture unchanged). Unit test `every_fleet_refusal_code_is_reported_as_its_bare_contract_line` pass. `cargo clippy --locked --all-targets -- -D warnings` pass. The four gates (layout, provenance, own-code, name policy) pass.
risks: The 20 added codes include some, such as `corrupt` and `unknown_origin`, that I took from the `code` function but did not trace to a Fleet verb. The unit test passes either way, so a code that no verb can reach would not be caught.
questions_for_g: none
