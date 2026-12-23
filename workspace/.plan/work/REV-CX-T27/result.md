## RESULT REV-CX-T27
status: done
summary: Reviewed the frozen Hub range db395b0f...65984b83. Found one P1 and seven P2 defects.
changes: .plan/work/REV-CX-T27/findings.md, .plan/work/REV-CX-T27/progress.md
verification: git show, git diff, git grep and git diff --check passed. All 24 source references validated against 65984b83.
risks: Static review only. Build and test evidence came from the lead’s verification lanes.
questions_for_g: none

### Findings

**Changes required.**

- **P1** `src/storage/db/drive_repair.rs:318` Fresh imports leave historical samples in packs, so an otherwise eligible, attested repair fails the materialised-row eligibility check.
- **P2** `src/storage/db/drive_repair.rs:1082` Changing only a fragment sample’s battery level keeps the repair at import commit, then makes the 1.4 publisher refuse the head on a pre-row digest mismatch.
- **P2** `src/storage/db/drive_repair.rs:1191` If a source correction matches the repair’s after-image, supersession restores the old destination over the imported correction.
- **P2** `src/storage/db/drive_repair/apply.rs:221` A geofence relabel causes undo to detach the samples while leaving the destination’s repaired start and distance intact.
- **P2** `src/storage/db/drive_repair/apply.rs:591` A failed retry clears pre-rows still named by a retained or frozen head.
- **P2** `src/storage/db/drive_repair/head_layer.rs:362` A byte-identical import under an empty layer reuses the snapshot ID and deletes its held repair-layer entry.
- **P2** `src/import/source_db/importer/physical_kept.rs:548` If publication is withheld after an activation crash, startup leaves the batch unsettled and the previous head refused.
- **P2** `src/import/source_db/importer/broken_drive_repair_apply.rs:166` An intervening import can supersede an interrupted batch, then settlement reports it complete because a different head is served.
