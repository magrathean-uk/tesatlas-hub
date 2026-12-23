## RESULT REV-CX-M03-T23
status: done
summary: verdict: changes-required
  reviewed: 28f9568
  Four findings; evidence in .plan/work/REV-CX-M03-T23/evidence.md.
changes: .plan/work/REV-CX-M03-T23/notes.md, evidence.md, progress.md; Hub untouched
verification: PASS frozen HEAD, clean Hub worktree and git diff --check 24a43dd..28f9568; no builds or tests
risks: Static inspection only; history-only still requires collectors and Legacy auth disabled
questions_for_g: none

### Findings

1. **P1 - Replay can block imports and subsequent collection.** `src/storage/db/import_finalization.rs:3027`: replay queues drive upserts before positions, then reconciliation deletes losing drives. Above 10,000 mutations, an upsert and its tombstone can fall in different batches; the earlier batch reads the deleted row and fails repeatedly in both import and collector publication. **Fix:** replay the final reconciled rows, or reduce the complete journal before batching.

2. **P1 - A widened winning drive stays stale on 2.1 clients.** `src/storage/db/import_finalization.rs:2963`: the correction journals only absent source drives. When a source drive wins and widens around a kept Hub position, its stored row changes but the raw base row remains. The successor treats the stored drive as inherited and never restates it. **Fix:** journal changed retained drives as upserts alongside loser tombstones.

3. **P1 - Interruption exposes an incomplete replacement lineage.** `src/import/source_db/importer.rs:1493`: the rebind retires the window lineage before the second PostgreSQL pass succeeds. Failure leaves window rows unpublished and covered source positions in the current base; ordinary journal draining cannot generate the missing source-position withdrawals. **Fix:** stage the base and complete seam deltas, then publish their final head atomically.

4. **P1 - Large imports break the promised 2.1 rebase.** `src/import/source_db/importer.rs:1407`: the owner’s history produces a multi-pack replacement base. `src/api/server/hub_sync_v1.rs:927` rejects such bases before checking retired receipts, returning 406 instead of signed `rebase_required`. **Fix:** provide and verify an admitted replacement route for the actual multi-pack lineage before retiring the window base.

### For the backlog

Direct coverage of the production two-pass orchestration; current added fixtures exercise its steps separately.
