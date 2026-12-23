## RESULT REV-M06-T02
status: partial
summary: verdict: changes-required
  reviewed: 6c29dc1
  Review complete with six blocking findings. The read-only sandbox rejected writing findings.md; findings are provided below.
changes: none
verification: PASS - frozen HEAD and main confirmed; git diff main...6c29dc1 inspected; working tree clean. No builds or tests run.
risks: Last-good-generation loss; unauthorised deletion; ineffective local admission.
questions_for_g: none
### Findings
Paths below are relative to `/Volumes/4TB/dev/worktrees/hub/M06-T02`.

1. Blocking - Newest archive counts without verification. `src/storage/data_recovery/encrypted_backup.rs:1037`, `:1052`. A destination writer can replace the closed partial before publication, or truncate the published archive before rotation. Rotation skips its pathname and unconditionally counts it as good. With keep=1, every previous genuine generation is deleted even when the replacement cannot restore. Required fix: preserve the written object's identity through publication, authenticate the complete published generation and protect that identity while authorising rotation; preserve older generations if this cannot be established.

2. Blocking - Damaged archives consume retention slots. `src/storage/data_recovery/encrypted_backup.rs:574`, `:1040`. Authentication stops after reading the manifest; member contents, final chunk and trailer are unread. Given genuine A then B, corrupt B beyond its manifest. A subsequent C with keep=2 counts damaged B and deletes genuine A. Required fix: fully authenticate candidates, including member digests and trailer, before counting or deleting them.

3. Blocking - Renaming a complete generation as a partial authorises its deletion. `src/storage/data_recovery/encrypted_backup.rs:622`. Rename a genuine archive to `.teslatlas-hub-backup-<its-generation-UUID>.partial`. Its manifest satisfies both cleanup checks, so the next backup deletes it before taking a snapshot. The new backup may then fail, losing the last good generation. Required fix: require trusted abandoned-run state and preserve complete authenticated generations found under partial names; filename suffix plus generation UUID is insufficient.

4. Blocking - Removal remains vulnerable to a pathname race. `src/storage/data_recovery/encrypted_backup.rs:580`, `:584`. After the metadata comparison succeeds, a destination writer can replace that pathname with another genuine generation or foreign file. The subsequent unlink deletes the replacement. This affects rotation and partial cleanup. Required fix: atomically claim candidates into a protected namespace, authenticate the claimed object and anchor operations with directory handles; skip deletion where that protection cannot be provided.

5. Blocking - Removability incorrectly implies ownership cannot be enforced. `src/storage/data_recovery/backup_admission.rs:61`. Removable APFS/HFS+ media with ownership enabled still enforce owners and permissions, but `MNT_REMOVABLE` alone selects `EncryptionOnly`. Foreign-owned or writable archives and destinations bypass admission. Required fix: retain POSIX admission wherever ownership is enforced; base exemptions on actual ownership capability rather than removable status.

6. Blocking - Local admission ignores ACL write access. `src/storage/data_recovery/backup_admission.rs:119`, `:140`. A Hub-owned mode-0700 directory can grant another account `add_file`/`delete_child` through a macOS ACL; a mode-0600 archive can similarly grant write access. Both pass admission while allowing substitution or modification. Required fix: inspect ACL access through held descriptors and refuse unsafe grants for directories and archives. Existing `src/platform/private_directory/tests.rs:300` covers the private-mode-plus-open-ACL case.

No additional secret-exclusion or restored-access defect was identified. No added attribution marker or apparent copied/adapted implementation was identified in the reviewed diff. These conclusions are from source inspection.
