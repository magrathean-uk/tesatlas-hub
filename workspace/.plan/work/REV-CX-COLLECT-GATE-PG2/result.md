## RESULT REV-CX-COLLECT-GATE-PG2
status: done
summary: Changes required for the landing pair reviewed at `f2ab878f` and `4f4e78d7`.
changes: `.plan/work/REV-CX-COLLECT-GATE-PG2/findings.md`, `.plan/work/REV-CX-COLLECT-GATE-PG2/progress.md`
verification: `git show`, `git grep` and `git diff` inspection completed. `git diff --check` and cross-branch path checks passed. The lead reported passing check, clippy and focused tests. This review ran no builds or tests.
risks: none beyond the findings
questions_for_g: none

### Findings

- **COLLECT-GATE P1 export replay — CLOSED.** Owner and Fleet defer replay when the gate is busy and can poll again.
- **COLLECT-GATE P2 restart — CLOSED.** A tick that may publish a first snapshot waits for the gate before committing.
- **COLLECT-GATE P2 hand-back reads — OPEN.** The four table reads share a snapshot, so a tick cannot split a charge sample from its parent. The seam plan still comes from a separate transaction.

- **P2 — Hand-back can serve a head containing positions its seam never saw.** `src/import/source_db/importer/physical_kept.rs:650`, `src/import/source_db/importer/physical_route.rs:389`, `src/storage/db/physical_v3_admission.rs:769`. A tick in a newly opened window can materialise a drive and its positions after the seam commits. The stage copies them under the earlier plan and its coverage digest. The new open window leaves the closed-coverage digest unchanged, so admission can serve the head.
- **P2 — A dry run can block the collector’s SQLite writes.** `src/storage/db/import_seam_ahead.rs:137`, `:173`, `:184`, `:244`. A write-producing dry run takes the write lock until rollback. SQLite serialises the writers, and the dry run commits no changes. Retries are bounded at three DEFERRED attempts plus one IMMEDIATE fallback, which takes the write lock before planning.
- **P2 — `PlanBasis` omits the required repair state.** `src/storage/db/physical_v3_admission.rs:1651`. Once T27b is present, a layer activation or first pre-row record can leave two basis reads equal, so PG-4 cannot detect that stale candidate through this API.
