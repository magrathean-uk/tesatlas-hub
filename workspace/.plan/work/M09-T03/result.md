## RESULT M09-T03
status: done
summary: Implemented at 61813d288ec3a858453f62fa589e61b2f652c3ae. Two local commits; working tree clean. Evidence: .plan/work/M09-T03/evidence.md.
changes: src/import/source_db/token_row.rs; src/import/source_db/mod.rs; src/import/source_db/reader/connection.rs; src/auth/source_token_envelope.rs
verification: Final-head cargo check --locked --tests -j 3 PASS; cargo test --locked --lib source_token_row -j 3 -- --test-threads 3 PASS (14 passed, 0 failed, 0 ignored); cargo clippy --locked --all-targets -j 3 -- -D warnings PASS; layout, provenance, strict naming and secret-scan gates PASS.
risks: Other-provider review and live proof remain with the orchestrator. Debug test linking reports an unwind-section size warning; tests pass.
questions_for_g: none
### Findings

C1 met: Separate connection reuses read-only snapshot preparation; history importer and witness unchanged.
C2 met: Other client backends refuse before the token query.
C3 met: Exactly one row required; both ciphertext caps enforced before decryption.
C4 met: Existing decryptor used; authentication, grammar and issuer failures mapped correctly.
C5 met: Secrets use zeroising buffers; Debug and errors are redacted, including partial decode failures.
C6 met: Fourteen fake-backed tests cover SQL, decisions and failure paths.
Shared hooks: reader/connection.rs exposes the connector and session constructor within the crate; auth/source_token_envelope.rs fixes the zeroising text hand-off.
Next: M09-T04 should call read_source_token_row after closing the history connection and acquiring its lifetime lock, then propagate the fixed error codes. API details: .plan/work/M09-T03/notes.md.
