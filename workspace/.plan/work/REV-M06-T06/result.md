## RESULT REV-M06-T06
status: done
summary: verdict: changes-required
  reviewed: cf4b2e6
  Eight earlier findings closed; one remains open. Seven blocking gaps below.
  Sandbox prevents writing findings.md or progress.md; findings returned inline.
changes: none
verification: PASS frozen HEAD, clean tree, empty specified diff, required result-file existence, strict name-policy, provenance and own-code scripts. No builds or suites run.
risks: Static review only; fresh-host operation and adversarial race scenarios were not executed.
questions_for_g: none
### Findings

Earlier findings, assessed individually at cf4b2e6. Paths are relative to the workspace repository.

| Earlier finding | Assessment and evidence |
|---|---|
| T01-1: incorrect KDF | Closed. Argon2id with bounded parameters and wiped working memory: `hub/src/storage/data_recovery/archive_crypto.rs:83`, `:111`; independent vectors: `hub/src/storage/data_recovery/tests/encrypted.rs:191`. |
| T01-2: plaintext backup staging | Closed for the encrypted operation. Memory-only catalogue copy: `hub/src/storage/data_recovery/encrypted_backup.rs:515`; encrypted scratch: `hub/src/storage/data_recovery/encrypted_scratch.rs:183`; scans during operation: `hub/src/storage/data_recovery/tests/encrypted.rs:473`. |
| T01-3: missing pins and maintenance coverage | Closed. Snapshot pins precede gate release: `hub/src/storage/data_recovery/encrypted_backup.rs:798`; GC honours them: `hub/src/storage/db/geofences_and_terrain.rs:1086`; real compaction and GC coverage: `hub/src/storage/data_recovery/tests/encrypted.rs:1165`. |
| T02-1: newest archive counts without verification | Closed for retention authorisation. Full authentication and written-object identity precede rotation: `hub/src/storage/data_recovery/encrypted_backup/retention.rs:608`; kept objects are rechecked at `:712`. Success reporting remains defective, finding 7 below. |
| T02-2: damaged generations consume slots | Closed. Full authentication before counting at `hub/src/storage/data_recovery/encrypted_backup/retention.rs:691` and before removal at `:805`. |
| T02-3: complete generation deleted as partial | Closed. Cleanup requires recorded run identity: `hub/src/storage/data_recovery/encrypted_backup/retention.rs:475`; complete authenticated partials are preserved at `:558`. |
| T02-4: pathname race during unlink | Closed for the original removal scenario. Descriptor-relative atomic claims at `hub/src/storage/data_recovery/encrypted_backup/retention.rs:244`; claimed candidates are authenticated before unlink at `:805`. |
| T02-5: removable media bypass admission | Closed. Classification uses actual ownership capability: `hub/src/storage/data_recovery/backup_admission.rs:104`. |
| T02-6: ACL admission ineffective | Open. Ordinary unsafe ACLs are rejected, but pathname substitution can bypass the listing: `hub/src/storage/data_recovery/backup_admission.rs:314`. See finding 1. |

1. **Blocking - ACL inspection still permits a substitution race.** `hub/src/storage/data_recovery/backup_admission.rs:314` obtains a pathname, runs `ls` against it, then checks device/inode at `:324`. Where an attacker can rename an ancestor, they can substitute an ACL-free object during `ls` and restore the original before the check. The held original's unsafe ACL is admitted. **Required fix:** inspect the held object's ACL through a descriptor-bound mechanism, or establish a protected pathname throughout inspection; add an ancestor-swap regression case.

2. **Blocking - shipped commands cannot restore the encrypted backup they produce.** `hub/src/application/main/dispatch.rs:780` and `:788` call directory-only verification and restore. Neither accepts a recovery password or calls the encrypted APIs. The older `backup` command still produces plaintext directory backups at `:1274`; their completion marker is an unkeyed digest (`hub/src/storage/data_recovery.rs:1125`). **Required fix:** provide shipped encrypted verification and restore commands with secure password input, use encrypted backup by default, and prevent unauthenticated format downgrades in this recovery flow.

3. **Blocking - a restored Hub with sync history requires an unavailable separate key export.** The bundle excludes the cursor key while preserving signed sync history. `hub/src/runtime/operator/authority.rs:140` detects that combination; `hub/src/application/main/dispatch.rs:1062` consequently waits for `restore-recovery-credentials` before starting the API. Bundle, password, fresh login and re-pairing cannot complete recovery. **Required fix:** regenerate the cursor key and rebuild or re-sign the affected sync state during restore, preserving history and invalidating old access, without requiring the old host's separate export.

4. **Blocking - full-bundle authentication occurs after plaintext extraction starts.** `hub/src/storage/data_recovery/encrypted_backup.rs:1396` streams members into ordinary staging files. Member writes occur at `:1323`, before the final authenticated chunk and trailer are checked at `:1349`. A bundle damaged near its end can therefore write a plaintext prefix before refusal; termination can leave that staging tree behind. This fails the brief's refusal-before-any-byte-restored condition. **Required fix:** fully authenticate a protected immutable input before plaintext extraction, or retain intermediate extraction encrypted until complete verification.

5. **Blocking - the fixed member cap remains.** `hub/src/storage/data_recovery/encrypted_backup.rs:899` refuses more than 4,096 members; pack enumeration also refuses at `:1052`, and restore validates the same bound in `hub/src/storage/data_recovery.rs:1025`. The frozen Backups decision explicitly requires no fixed member cap. **Required fix:** replace history-dependent count and manifest limits with bounded streaming or another scalable representation, and verify backup and restore above the existing ceiling.

6. **Blocking - unattended password storage does not implement the decided Mac Keychain protection.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:76` saves the password as plaintext `backup-password`; `hub/src/runtime/backup_schedule.rs:137` reads only that file. Its reader checks mode bits (`hub/src/runtime/backup_schedule/password.rs:52`) but ignores macOS ACLs that can grant another account read access despite mode 0600. **Required fix:** use Mac Keychain for unattended unlock; any retained file-input path must reject effective foreign read/write ACL access.

7. **Blocking - an invalid published file is recorded as the last good backup.** Publication renames the closed partial by pathname (`hub/src/storage/data_recovery/encrypted_backup/retention.rs:318`). Authentication failure is treated merely as a rotation warning (`:626`), while ownership-free destinations skip that authentication entirely (`:605`). The operation nevertheless returns success (`hub/src/storage/data_recovery/encrypted_backup.rs:984`), which updates `last_success_ms` and `last_generation` (`hub/src/runtime/backup_schedule.rs:238`). A substituted partial can therefore become the GUI's “last good” backup. **Required fix:** always authenticate the complete published generation and establish its written-object identity before reporting success; distinguish invalid publication from pruning failure.

The encrypted payload removes the Hub's own credential pair, including access and refresh tokens (`hub/src/storage/data_recovery.rs:2292`), and refuses unclean pre-upgrade credential state (`:2244`). No TeslaMate token inclusion or password logging was identified. Device listing includes vehicle grants, and revoke reaches the existing transactional revocation path (`hub/src/application/main/control.rs:417`, `:444`; `hub/src/storage/db/identity_and_audit.rs:585`). Ownership-free destinations retain every generation as decided (`hub/src/storage/data_recovery/encrypted_backup/retention.rs:605`).

Rule 1: no apparent copied or adapted project implementation was identified; the own-code scan reported zero unallowed markers. `hub/src/storage/data_recovery/archive_crypto.rs:8` attributes the STREAM construction to its paper's authors and references Argon2id/age at `:5`; these are standards/design citations, not evidence of copied source.
