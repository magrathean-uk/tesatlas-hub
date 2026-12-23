## RESULT REV3-CX-M06-T15
status: done
summary: verdict: approve
  answer: yes
  reviewed: 17f7cf1
  Finding 11: closed; the signal thread holds the prompt lock until process exit.
  Sandbox prevents findings.md and progress.md writes; findings are included below.
changes: none
verification: PASS frozen HEAD and clean tree; git diff --check 1280db9...17f7cf1; repository layout, provenance, strict name policy and own-code checks (zero markers). No builds or tests run.
risks: Static review; author test receipts not independently rerun; simulated ENOSPC does not exercise every filesystem write.
questions_for_g: none

### Findings

No blocking findings against DEC-128. Paths are relative to the workspace.

1. **Non-blocking, closed - encrypted backup and rotation.** `hub/src/storage/data_recovery/archive_crypto.rs:332` propagates short-write and ENOSPC failures; `hub/src/storage/data_recovery/encrypted_backup.rs:1393` requires completion and successful file sync before publication. The error branch at `:1163` returns before authentication and rotation at `:1185` and `:1198`. Publication uses a no-replace rename and propagates directory-sync failure (`hub/src/storage/data_recovery/encrypted_backup/retention.rs:362`). A failed publish cannot trigger rotation or replace the previous good generation. Required fix: none.

2. **Non-blocking, closed - plaintext backup, including the store copy.** `hub/src/storage/db/maintenance.rs:688` propagates `fs::copy` errors; `:643` attempts removal of the failed payload and returns the error. The caller also removes the unpublished payload before returning (`hub/src/storage/data_recovery.rs:454`). Streamed manifest and completion-marker writes must both finish and sync before publication (`hub/src/storage/data_recovery/streamed_directory.rs:54`, `hub/src/storage/data_recovery.rs:2123`). Existing generations and live payload files are untouched. Required fix: none.

3. **Non-blocking, closed - restore members and metadata.** Encrypted member writes and syncs propagate errors (`hub/src/storage/data_recovery/encrypted_backup.rs:1589`); listed and streamed plaintext restores share checked copying, flushing and syncing (`hub/src/storage/data_recovery.rs:1855`). Migration, sealing, catalogue rebuilding, cursor-key creation and no-op rewriting operate inside staging and propagate failures before publication (`hub/src/storage/data_recovery.rs:683`, `hub/src/storage/data_recovery/cursor_reissue.rs:324`). Publication never replaces an existing target. Required fix: none.

4. **Non-blocking, closed - finding 11.** `hub/src/storage/data_recovery/recovery_password.rs:484` retains the mutex guard across restoration and the non-returning `process::exit`; activation at `:349` takes that same mutex. The new PTY regression covers the previously missed ordering. Required fix: none.

Rule 1: no apparent copied or adapted implementation or new external attribution marker identified in the reviewed diff. No TeslaMate source opened.

For the backlog:

5. **Non-blocking - coverage limits.** `hub/src/storage/data_recovery/tests/m06_t15.rs:1172` injects plaintext backup exhaustion at the envelope, bypassing the store payload copy. Restore finalisation writes also bypass `VolumeFile`. Required follow-up: add targeted failure coverage for store copying, SQLite finalisation and regenerated metadata; these paths support approval by static inspection.

6. **Non-blocking - documentation overstates cleanup.** `hub/docs/operations/backup-and-recovery.md:75` promises unfinished-file removal, but `hub/src/storage/data_recovery/encrypted_backup/retention.rs:611` deliberately retains partials on ownership-free volumes and when protected cleanup cannot start. A restore parent-sync failure after rename can also leave a complete new target (`hub/src/storage/data_recovery/encrypted_backup/restore_staging.rs:371`). Required fix: qualify cleanup and publication promises. These cases still return failure and preserve prior backups and live data.

7. **Non-blocking under DEC-128 - recorded race limits remain.** The second-read publication replacement window (`hub/src/storage/data_recovery/encrypted_backup/retention.rs:495`) and pathname-directed SQLite phases (`hub/src/storage/data_recovery.rs:693`) remain unchanged. Required follow-up: close findings 5 and 6 before distribution beyond G, as already ruled.
