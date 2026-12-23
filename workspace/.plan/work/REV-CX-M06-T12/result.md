## RESULT REV-CX-M06-T12
status: partial
summary: verdict: changes-required
  reviewed: fba52bd
  Independent Codex review complete. Claude authored these commits; no prior review had occurred.
  findings.md and progress.md could not be written because the filesystem sandbox is read-only.
changes: none
verification: Frozen HEAD confirmed; scripts/verify-own-code.py PASS (0 hits); scripts/verify-provenance.py PASS; scripts/verify-repository-layout.py PASS; scripts/verify-name-policy.py --strict PASS. No builds or tests run, as instructed.
risks: Cross-process Keychain behaviour not executed; Linux compilation not verified; findings provided inline only.
questions_for_g: none

### Findings

1. **Blocking - service partition authorisation missing.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:87`: the app supplies trusted applications but does not authorise the separately ad-hoc-signed service in the Keychain partition list. Apple’s implementation assigns the creator’s partition and checks partition membership separately from trusted applications. Source-based inference: the service can be refused immediately after saving, and re-saving repeats the problem. Required fix: authorise both specific identities without broadening access; prove app-created-item reads from a separate service process, plus locked, denied and re-signed cases using a disposable keychain. See [partition validation](https://github.com/apple-oss-distributions/Security/blob/main/securityd/src/acls.cpp), [initial assignment](https://github.com/apple-oss-distributions/Security/blob/main/securityd/src/localkey.cpp) and [ad-hoc identity](https://github.com/apple-oss-distributions/Security/blob/main/securityd/src/clientid.cpp).

2. **Blocking - failed replacement destroys the existing password.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:79`: deletion commits before `SecItemAdd`. A crash or failed add leaves no item, losing the sole stored copy. Required fix: update transactionally or retain a recoverable old item until the replacement is committed and verified. Test interruption and add failure after an existing password has been saved.

3. **Blocking - migration removes the file without verified read-back.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:165`: successful storage is followed directly by unlinking. Neither password validity nor readability by the service is verified. Required fix: validate the service’s password contract, read back and compare through the intended access policy, then remove the source. Verification failure must preserve the file.

4. **Blocking - migration bypasses the ACL refusal.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:176`: Swift checks owner and mode but never checks ACLs. A mode-0600 owner-owned file with another account’s read/write grant is imported and removed, despite the Rust refusal added in 36ce1b9. Required fix: apply equivalent ACL refusal before migration; add Swift tests for read grants, write grants and deny-only ACLs.

5. **Blocking - a reappearing file overwrites the authoritative Keychain password.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:158`: every load/save migrates the pathname without checking for an existing item. A crash after saving a new password but before removing an old file causes the next load to restore the old password. Required fix: make migration idempotent; retain an existing item and report conflicting file contents. A newly created foreign-owned file is refused, but the ACL bypass in finding 4 permits foreign modification of an owner-owned file.

6. **Blocking - migration failures and retained plaintext are hidden.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:147` and `:210`: `try?` discards migration errors. If storage succeeds but unlink fails, both copies remain while load/save reports success; the service reads the item and never displays its missing-item migration message. Required fix: surface failed or incomplete migration, including dual copies after interruption, and test unlink failure and restart recovery.

7. **Blocking - migration does not preserve file identity.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:182` and `:166`: the file is sampled once, its descriptor closes, and the pathname is later unlinked after Keychain interaction. Concurrent growth can yield a truncated password; replacement can cause deletion of a different file. Required fix: preserve and revalidate source identity/content through migration, refuse changes and remove only the verified source. Add growth and replacement tests.

8. **Blocking - the Rust ACL check can inspect a different file.** `src/runtime/backup_schedule/password.rs:121`: `ls` resolves the pathname independently of the open descriptor. Swapping in a clean file for the listing and restoring the original before the inode check bypasses the ACL refusal. Required fix: inspect the opened file’s ACL through its descriptor, or prevent pathname replacement throughout inspection. Add a controlled replacement test.

9. **Blocking - an altered short item returns the wrong refusal.** `src/runtime/backup_schedule/keychain.rs:60`: a non-empty UTF-8 value shorter than 12 characters passes this reader, then archive validation returns `backup_failed`. The required refusal is `backup_password_unavailable`. Required fix: validate the minimum password length here and test the refusal through `StoreBackupRunner`.

10. **Blocking - the Linux ACL test fails when its fixture succeeds.** `src/runtime/backup_schedule/tests.rs:466`: `setfacl --modify user:nobody:r` recalculates the ACL mask, producing mode 0640; line 473 asserts 0600. Required fix: use platform-correct fixtures/assertions and separately exercise the Linux ACL parser with an explicit zero mask. See [setfacl mask behaviour](https://man7.org/linux/man-pages/man1/setfacl.1.html).

Trust is based on captured code identity, not pathname alone. Ad-hoc rebuilds change that identity; compatible designated requirements can survive signed updates. Arbitrary same-user processes are not automatically trusted. See [Apple’s identity guidance](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements/).

Deprecation alone is not a defect: [Apple DTS still describes this file-Keychain sharing approach](https://developer.apple.com/forums/thread/836816). The service disables authentication UI around reads, maps Security errors to fixed refusal text, and has no file fallback. No password exposure in logs, errors, arguments or environment was found. No apparent copied/adapted implementation or new attribution marker was found.
