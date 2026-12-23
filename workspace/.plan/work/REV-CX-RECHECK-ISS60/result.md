## RESULT REV-CX-RECHECK-ISS60
status: done
summary: Approve at `01acdb15`. All seven findings are closed. No new P1 or P2 defects found.
changes: `.plan/work/REV-CX-RECHECK-ISS60/findings.md`, `.plan/work/REV-CX-RECHECK-ISS60/progress.md`
verification: `git show`, `git diff` and `git grep` inspection completed. `git diff --check de8fc4fb..01acdb15` and `git diff --check 4c6c8754..01acdb15` passed. No checkout, build or tests.
risks: After an explicit compatibility import changes history, physical sync stays refused until a full import succeeds. If the source is unavailable, restart and hand-back cannot recover the head.
questions_for_g: none

### Findings

1. **CLOSED** Both backup formats refuse a pending committed or unreadable intent under the publication gate before kept conversion. `src/storage/db/maintenance.rs:598`, `src/storage/db/import_publication.rs:345`.
2. **CLOSED** Reclaim and kept-file sweeps protect each moved capture file before the kept record is updated. `src/storage/db/catalogue_maintenance.rs:489`, `src/import/source_db/importer/physical_kept.rs:286`.
3. **CLOSED** History-changing compatibility imports refuse the older physical head even on stores with no prior revision. Normal installed stores cannot enter that specific refusal on upgrade or through full imports and hand-backs. A later successful full import can publish again even if its history fingerprint is unchanged. `src/storage/db/import_publication.rs:150`, `src/application/main/migration.rs:434`, `src/import/source_db/importer/physical_kept.rs:619`, `src/storage/db/import_finalization.rs:2321`.
4. **CLOSED** Abort and restart restore the one committed predecessor. A second retry carries it forward, with its files held in either location. A successful replay resolves it, and a successful captured successor replaces it atomically. No abort, restart or second captured retry path drops both. `src/storage/db/import_publication.rs:164`, `src/storage/db/import_publication.rs:198`, `src/storage/db/import_publication.rs:275`, `src/storage/db/import_publication.rs:419`, `src/import/source_db/importer/import_publication.rs:468`.
5. **CLOSED** Hand-back checks for a pending intent before pruning an adopted first-head capture. `src/import/source_db/importer/physical_kept.rs:594`.
6. **CLOSED** Adoption failure returns an error and retains the intent and files for replay. `src/import/source_db/importer/import_publication.rs:386`.
7. **CLOSED** The gated sweep removes interrupted capture candidates and their SQLite side files. `src/import/source_db/importer/import_publication.rs:165`, `src/import/source_db/importer/import_publication.rs:174`.
