## RESULT M09-T22
status: done
summary: Fixed review finding 1 in commit a2fe2572. Outside test and journey-doubles builds, the library no longer contains the generic `SignInAttempt` (its type, methods and export) or the vault's unbounded `begin_sign_in`, `store_hub_grant` and `finish_hub_grant_aftercare`. A release or plain debug library therefore cannot commit a pending Fleet sign-in except through the permit-checked begin.
This run also fixed a gate the paused run left wrong: the `use super::*` in fixtures.rs was limited to cfg(test), which broke the journey-doubles Fleet writers. It now also covers journey-doubles.
The previous lane job had been cut off with no output. I re-ran it once and it passed. Notes are in the Round 2 section of .plan/work/M09-T22/notes.md.
changes: src/auth/credential_sign_in.rs, src/auth/credential_sign_in/observe.rs, src/auth/credential_sign_in/protocol.rs, src/auth/credential_sign_in/tests.rs, src/auth/credential_vault.rs, src/auth/credential_vault/fixtures.rs, src/auth/credential_vault/types.rs
verification: day lane (job M09-T22-r3, on the tree committed as a2fe2572):
- `cargo check --locked --lib`: pass. With `--features journey-doubles`: pass.
- `cargo clippy --locked --lib -- -D warnings`: pass. With `--all-targets`: pass.
- `cargo test --locked --lib`, by filter: `generic_sign_in_attempt_is_absent_outside_test_builds` 1 passed. `fleet` 256 passed, 2 ignored. `credential_sign_in` 55 passed. `credential_vault` 60 passed. 0 failed in all four.
- Four gates (layout, provenance, own-code, name policy strict): pass after the commit.
- The new test fails on f19e2a8f by construction, since that tree has no gates. This is recorded in the paused run's notes and was not re-run here.
risks: The binary-test filter `credential_sign_in_core` matched 0 tests, so the binary's sign-in journey tests were compiled (by Clippy --all-targets) but not run here. They are left to the night suite.
questions_for_g: none
