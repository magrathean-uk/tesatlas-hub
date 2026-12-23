## RESULT REV-CX-B3-STORAGE
status: done
summary: Single review pass completed. Five findings recorded in .plan/work/REV-CX-B3-STORAGE/findings.md.
changes: .plan/work/REV-CX-B3-STORAGE/findings.md; .plan/work/REV-CX-B3-STORAGE/progress.md
verification: PASS - targeted git show, git diff and git grep; output files read back. No builds or tests run.
risks: Findings are source-traced, not executed reproductions; combined integration not reviewed.
questions_for_g: none
### Findings
M08-T29, f5ebb657: changes required.

- P1, src/storage/db/catalogue_maintenance.rs:254 - directory symlinks allow reclaim to delete matching files outside the store.

M08-T31, 0ff73aef: approve. No correctness or fence findings.

M06-T21, 8f36afd4: changes required.

- P1, src/storage/data_recovery/encrypted_backup.rs:1149 - default TMPDIR bypasses containment checks, allowing scratch inside data or destination.
- P1, src/storage/data_recovery/encrypted_backup.rs:1172 - admitted scratch descriptor is dropped; path replacement can redirect scratch writes.
- P2, src/storage/data_recovery/encrypted_backup.rs:1263 - scratch attaches before catalogue-growth budget refusal.
- P2, macos/TesatlasHubApp/TesatlasHubApp/BackupSettingsView.swift:327 - app shows static guidance instead of the three measured needs before starting.
