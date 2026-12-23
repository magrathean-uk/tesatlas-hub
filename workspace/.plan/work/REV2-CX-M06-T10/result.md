## RESULT REV2-CX-M06-T10
status: done
summary: verdict: changes-required
  reviewed: 1280db9
  Seven findings closed within the owned files; four remain open.
  Read-only sandbox prevents findings.md and progress.md writes; findings follow inline.
changes: none
verification: PASS frozen HEAD, clean tree, diff --check, repository layout, provenance, strict name policy and own-code check (zero markers). No builds or tests run.
risks: Race conclusions are static, without runtime reproduction; author test receipts not independently rerun; full library and binary suites remain with coordinator.
questions_for_g: none

### Findings

Paths below are relative to hub/. Closed entries are non-blocking and require no further fix.

1. **Closed - T10 finding 1, within this block’s files.** `src/storage/data_recovery.rs:2181` reads manifest rows individually and retains snapshot identities per vehicle. `src/storage/data_recovery/encrypted_backup.rs:1230` fetches selected manifests separately; no-op bodies retain their aggregate bound. The footprint test at `src/storage/data_recovery/tests/m06_t15.rs:263` would catch reintroducing the selector’s whole-history collection. This establishes scoped closure, not bounded memory for the complete backup/restore path.

2. **Open, blocking - T10 finding 2: streaming reserves remain incomplete.** Initial admission now counts member allocation, metadata, archive records, tags and pin rows. However, `src/storage/data_recovery/encrypted_backup.rs:1122` checks archive space only before writing; `:365` subsequently writes without checking the reserve. Plaintext copying at `src/storage/data_recovery/streamed_directory.rs:215` likewise has no ongoing capacity check. Encrypted restore checks before each member (`src/storage/data_recovery/encrypted_backup.rs:1847`), leaving a long individual member unchecked. Concurrent volume consumption can therefore exhaust space during an admitted run.
   **Required fix:** enforce the reserve at bounded byte intervals throughout these writes. Add space-loss regressions during backup, plaintext copying and one large encrypted-restore member. Existing capacity tests cover initial backup admission and space loss between small restore members.

3. **Closed - T10 finding 3.** `src/storage/data_recovery.rs:2304` streams the no-op directory, validates each entry against its selected catalogue manifest and checks exact cardinality. The 4,113-no-op producer-to-restore test at `src/storage/data_recovery/tests/m06_t15.rs:387` would catch the original ceiling regression.

4. **Closed - T10 finding 4.** `src/storage/data_recovery.rs:475` selects streamed plaintext directories above 4,096 members; smaller generations retain v4. `src/storage/data_recovery/streamed_directory.rs:30` publishes v5 without a member list. The creation, verification, restore and damaged-pack assertions at `src/storage/data_recovery/tests/m06_t15.rs:310` cover the repaired behaviour.

5. **Open, blocking - T11 finding 1: the replacement window moves into the second read.** `src/storage/data_recovery/encrypted_backup/retention.rs:187` opens the final name again and hashes that descriptor. Replacing its directory entry after this open leaves the reader hashing the displaced genuine file. The expected digest still matches, while `:513` skips final binding checks for EncryptionOnly destinations, allowing success for a corrupt published pathname. Same-length mutation of already-hashed bytes has the equivalent problem.
   **Required fix:** establish stable content and pathname binding across the final read, or refuse success where the volume cannot provide it. Add replacement-during-second-read and mutation-after-hashing regressions. The test at `src/storage/data_recovery/tests/m06_t15.rs:550` changes the file during the first authentication pass and misses this remaining window.

6. **Open, blocking - T11 finding 2: SQLite work remains pathname-directed.** Descriptor-based extraction, sweeping and container-relative publication repair the tested persistent swaps. However, `src/storage/data_recovery.rs:690` checks binding before pathname-based migration, sealing and cursor reissuance (`:693`, `:706`, `:725`), then checks again at `:727`. A same-user swap and swap-back during those operations can redirect reads or writes without either check detecting it. The author’s stated residual therefore leaves this finding open.
   **Required fix:** bind those operations to the held tree, or otherwise prevent namespace substitution throughout them. Add a deterministic swap-and-swap-back regression inside a mutable SQLite phase. Existing extraction and pre-publication swap tests do not cover it.

7. **Closed - T11 finding 3.** `src/storage/data_recovery/encrypted_backup/retention.rs:1029` checks all kept generations after candidate authentication and before unlink. Doubt returns the candidate; publication errors now account for completed removals. The exact newest-truncated-at-rotate_remove regression at `src/storage/data_recovery/tests/m06_t15.rs:599` checks that the previous generation survives and verifies.

8. **Closed - T11 finding 4.** `src/storage/data_recovery/encrypted_backup/restore_staging.rs:401` propagates listing, inspection, lock and removal failures, distinguishing a busy lock. Restore propagates the sweep result before opening the archive (`src/storage/data_recovery/encrypted_backup.rs:1824`). The test at `src/storage/data_recovery/tests/m06_t15.rs:894` covers refusal and subsequent recovery, although injected hook errors do not directly prove real syscall-error propagation.

9. **Closed - T11 finding 5.** `src/storage/data_recovery/encrypted_backup/restore_staging.rs:78` includes both staging namespaces and interrupted sweep claims. `src/storage/data_recovery.rs:349` adds lifetime locks to shared-format staging. The legacy-leftover and active-lock assertions at `src/storage/data_recovery/tests/m06_t15.rs:870` catch the original omission.

10. **Closed - T11 finding 6.** Cancellation reaches member/chunk reads (`src/storage/data_recovery/encrypted_backup.rs:1581`, `:1704`), raw confirmation reads (`src/storage/data_recovery/encrypted_backup/retention.rs:193`) and rotation, including its final pre-unlink check (`:1026`). The test at `src/storage/data_recovery/tests/m06_t15.rs:646` checks cancelled read-back, preservation of the previous generation and release of the scheduler slot.

11. **Open, blocking - carried T08 finding 6: termination is not serialised completely with activation.** `src/storage/data_recovery/recovery_password.rs:345` correctly holds the mutex until the mode-changing child exits. However, the signal thread releases that mutex when restore_after_signal returns (`:475`), before process exit at `:471`. If it sees no active prompt, activation can acquire the mutex and launch stty in that gap; parent termination can then leave the child applying hidden-input mode afterwards.
   **Required fix:** hold exclusion through termination, or record a stopping state under the mutex that activation must check. Add a deterministic signal-before-activation-lock regression. The test at `src/storage/data_recovery/tests/m06_t15.rs:957` signals after activation holds the mutex and misses this ordering.

Format assessment: directory filename/kind agreement is enforced at `src/storage/data_recovery.rs:1452`; encrypted archives exclude the directory kind at `src/storage/data_recovery/encrypted_backup.rs:1522`. Directory totals are recomputed at `src/storage/data_recovery/streamed_directory.rs:279`; encrypted counts and bytes are checked before member creation and at stream end (`src/storage/data_recovery/encrypted_backup.rs:1734`, `:1748`). No format-confusion or crafted-count bypass was identified. Existing encrypted negative tests cover ordering and count mismatches; equivalent new-directory envelope/count negatives are absent.

Regression assessment: the selector footprint, no-op ceiling, plaintext ceiling, retention and legacy-leftover tests distinguish the old behaviour by inspection. Seam-dependent tests require the new hooks/helpers to be backported before an old-code run is meaningful. No failing-before runs were independently established, and no existing test was weakened.

Rule 1: no apparent copied/adapted implementation or new external attribution marker was identified. No TeslaMate source was opened.

For the backlog: unchanged history-sized collections in src/storage/db/catalogue_maintenance.rs and src/storage/data_recovery/cursor_reissue.rs still prevent an end-to-end bounded-memory claim. They are outside this block and were not reopened.

Final verdict remains changes-required.
