## RESULT REV-CX-ISS60
status: done
summary: Verdict: changes required. Reviewed Hub 4c6c8754 against 8c673064 and incoming reclaim at 5c30476e.
changes: .plan/work/REV-CX-ISS60/findings.md, .plan/work/REV-CX-ISS60/progress.md
verification: Git show, diff and grep inspection completed. `git diff --check` passed for both commit ranges. No checkout, build or tests.
risks: An incomplete backup can permanently strand 1.4 sync after source takeover. Reclaim can delete the only recovery copy.
questions_for_g: none

### Findings

- **P1** `src/storage/db/maintenance.rs:598` — Backup can copy a committed intent without its capture. After restore, 1.4 stays refused across starts and hand-backs if the source is gone. The smallest fix is to refuse backups under the shared gate while a committed or unreadable intent exists.
- **P1** `src/import/source_db/importer/import_publication.rs:286` — A kill between a kept-file rename and the catalogue swap lets `storage-census --reclaim` delete the moved file. Legacy kept conversion during backup can delete it too.
- **P2** `src/storage/db/import_publication.rs:123` — Public compatibility-only import paths can commit changed history without recording a revision, leaving the older physical head eligible.
- **P2** `src/storage/db/import_publication.rs:229` — A new staging intent overwrites an earlier committed intent after a retryable refusal. If the new import aborts, the committed capture becomes unreachable.
- **P2** `src/import/source_db/importer/physical_kept.rs:582` — After a first-import crash, a temporary decode failure can send hand-back down the no-head branch, which deletes the adopted capture.
- **P2** `src/import/source_db/importer/import_publication.rs:358` — A transient adoption failure can discard the recovery capture and still report publication success. A later coverage change leaves hand-back without a replay base.
- **P3** `src/import/source_db/stage/kept_archive.rs:275` — A kill during capture can strand a full raw SQLite stage under `packs/import-publication/.staging`, outside the existing sweeps.
