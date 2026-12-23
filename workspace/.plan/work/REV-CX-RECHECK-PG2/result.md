## RESULT REV-CX-RECHECK-PG2
status: done
summary: Verdict changes required. Reviewed PG-2 `3465c17d` with COLLECT-GATE `f2ab878f`. Both prior P2s are closed, quiet-store rebind restatement is unchanged, and two new P2s remain.
changes: `.plan/work/REV-CX-RECHECK-PG2/findings.md`, `.plan/work/REV-CX-RECHECK-PG2/progress.md`
verification: `git show`, `git diff` and `git grep` completed. `git diff --check` passed for the repair and both branch deltas. Cross-branch `git diff --exit-code` checks passed. No checkout, merge, build or tests run.
risks: 1.4 publication can stay refused after writers go quiet. Production can serve a drive the applied seam would require it to restate.
questions_for_g: none

### Findings

- **CLOSED, hand-back read P2.** The seam and the rows used for publication come from one snapshot. `src/storage/db/import_seam_ahead.rs:159`, `src/import/source_db/importer/physical_kept.rs:659`, `src/import/source_db/importer/physical_route.rs:423`.
- **CLOSED, planning write-lock P2.** The dry run rolls back its read transaction. An accepted hand-back takes the write lock only for apply. `src/storage/db/import_seam_ahead.rs:85`, `src/storage/db/import_seam_ahead.rs:211`, `src/storage/db/import_seam_ahead.rs:219`.
- **Quiet-store rebind unchanged.** It still reads its own post-apply rows through the original query. `src/storage/db/import_finalization/window_rebind.rs:327`, `src/storage/db/import_seam_ahead.rs:1236`.
- **New P2, retry exhaustion can strand publication.** The loop stops after five attempts. A new open window itself blocks subsequent seam reads, so continuous polling in that window cannot drive all five attempts. Five gate-free commits while coverage is closed can exhaust them. The error aborts the vehicle loop, and the supervisor has no retry tied to that failure. `src/storage/db/import_seam_ahead.rs:137`, `src/storage/db/collection_coverage.rs:743`, `src/import/source_db/importer/physical_kept.rs:569`, `src/runtime/operator/authority.rs:784`.
- **New P2, production can serve a seam the applied store would reject.** Removing an inherited drive’s sole Hub-range position outside coverage can change the decision from keeping the longer stored drive to packing the source copy. The tombstone matches the simulated journal, so production can commit and serve the longer drive. The post-apply digest check would catch the change, but it now runs only in tests. `src/storage/db/import_seam_ahead.rs:235`, `src/storage/db/import_seam_ahead.rs:242`, `src/storage/db/import_seam_ahead.rs:864`, `src/import/source_db/importer/physical_route.rs:544`.
