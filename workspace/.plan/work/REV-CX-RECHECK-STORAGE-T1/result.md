## RESULT REV-CX-RECHECK-STORAGE-T1
status: done
summary: Verdict changes required. All three original findings closed; one new P2. Report: .plan/work/REV-CX-RECHECK-STORAGE-T1/findings.md
changes: .plan/work/REV-CX-RECHECK-STORAGE-T1/findings.md and progress.md
verification: git show, git diff, git grep, frozen-tip resolution, diff --check and report checks PASS
risks: Static inspection only; no builds or runtime tests.
questions_for_g: none
### Findings
- 1 CLOSED: hub/src/import/source_db/importer/physical_kept.rs:500 protects the surviving record’s files.
- 2 CLOSED: hub/src/storage/db/maintenance.rs:603 converts legacy bases before snapshot creation.
- 3 CLOSED: hub/src/import/source_db/stage.rs:1344 syncs the new directory’s parent.
- NEW P2: hub/src/import/source_db/importer/physical_kept.rs:450 propagates conversion failure without cleaning unpublished generations. Repeated refused backups can accumulate full archives until free-space admission prevents recovery.
