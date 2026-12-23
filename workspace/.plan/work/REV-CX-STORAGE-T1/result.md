## RESULT REV-CX-STORAGE-T1
status: done
summary: Changes required. Reviewed 7354fb78..5924a944 in one static pass.
changes: .plan/work/REV-CX-STORAGE-T1/findings.md; .plan/work/REV-CX-STORAGE-T1/progress.md
verification: PASS - git show, diff, grep, rev-parse and diff --check; no builds or runtime tests.
risks: Static inspection only; crash behaviour was not executed.
questions_for_g: none

### Findings

- P1 - `src/import/source_db/importer/physical_kept.rs:415`: failed catalogue removal still deletes the referenced archive/source pair. The raw-file variant predates this change.
- P2 - `src/storage/db/physical_v3_admission.rs:1759`: backups omit live legacy replay bases but retain their catalogue references; restore succeeds without replay dependencies.
- P2 - `src/import/source_db/stage/kept_archive.rs:249`: first creation of `physical-kept` does not sync its parent before catalogue publication, risking an unreachable pair after power loss.

Full evidence: `.plan/work/REV-CX-STORAGE-T1/findings.md`.
