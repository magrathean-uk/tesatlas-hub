## RESULT REV-M06-T01
status: done
summary: verdict: changes-required
  reviewed: c43530f
  Three blocking findings. Returned inline because the managed read-only sandbox prevents writing findings.md.
changes: none
verification: PASS frozen-diff inspection and git diff --check; tests not run as instructed; coordinator log empty; clean-development doctor FAIL (lifecycle lock).
risks: Runtime verification unavailable; storage diagnostic reports a dead/unverifiable lifecycle-lock owner, with no repairs made.
questions_for_g: none
### Findings

1. **Blocking - password derivation does not match the specified format.** `src/storage/data_recovery/archive_crypto.rs:99` derives keys using PBKDF2-HMAC-SHA-256 in a bespoke container. The frozen Backups decision requires a reviewed password-based AEAD format using age/scrypt or Argon2id. The optional random-password generator does not resolve this: callers can supply passwords of only 12 characters. **Required fix:** implement the specified format and KDF, account for its parameters within the memory budget, and verify compatibility with independent format/KDF vectors.

2. **Blocking - plaintext is staged on disk.** `src/storage/data_recovery/encrypted_backup.rs:303` creates a plaintext `hub.sqlite` scratch copy before encryption; `:448` also writes plaintext no-op bodies. Private permissions and normal cleanup do not satisfy the no-plaintext-staging requirement, and process termination can leave these files behind. `src/storage/data_recovery/tests/encrypted.rs:206` checks the destination during writes but checks scratch only after completion, allowing this violation to pass. **Required fix:** eliminate plaintext backup staging, including SQLite side files, and make the test inspect scratch while the operation is running.

3. **Blocking - required pack pins and maintenance coverage are absent.** `src/storage/data_recovery/encrypted_backup.rs:292` retains the publication gate until `:371`, instead of releasing it after the catalogue snapshot and protecting its packs through a pin row. This blocks publication throughout archive streaming and provides no pin contract for GC or compaction. The test at `src/storage/data_recovery/tests/encrypted.rs:570` probes lock acquisition and manually removes/rewrites a pack; it does not exercise actual compaction or GC. **Required fix:** establish snapshot pack pins under the gate, release the gate after copying the catalogue, retain pins through completion/failure, and test real maintenance paths against those pins.

No additional nonce, chunk-authentication or restore-publication defect was identified by static inspection. No apparent copied/adapted implementation or foreign attribution marker was found in the diff.
