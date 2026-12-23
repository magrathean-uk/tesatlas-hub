## RESULT REV-CX-T28
status: done
summary: Reviewed `65984b83...9448ba2a`. All eight verbs use the authenticated owner channel and existing service gates. Automatic passes require a stored On, and the repair paths reach only local history and pack publication.
changes: `.plan/work/REV-CX-T28/findings.md`, `.plan/work/REV-CX-T28/progress.md`
verification: `git rev-parse`, `git merge-base` and `git diff --check` passed. Static review used `git show`, `git diff` and `git grep`. Build and test results came from the lead’s lane.
risks: none beyond the findings
questions_for_g: none

### Findings

**Verdict: changes required.** Eleven P2 findings and no P1 findings. Full traces are in `.plan/work/REV-CX-T28/findings.md`.

- P2 · `src/runtime/operator/authority.rs:1404` · Protect can invalidate the current head without publishing a replacement. Check now can then report no change while the head remains unavailable.
- P2 · `src/runtime/broken_drive_repair.rs:489` · Repair passes release the window lock and only sample backup state, allowing either operation to start during a pass.
- P2 · `src/runtime/operator/authority.rs:1467` · Undo can change history during an open window, a closing hand-back or a backup that has finished taking its snapshot.
- P2 · `src/runtime/broken_drive_repair.rs:544` · A synced ledger close can admit repair before hand-back reaches the catalogue.
- P2 · `src/import/source_db/importer/physical_kept.rs:556` · Repairing one vehicle can enter publication and resume another vehicle’s pending import.
- P2 · `src/runtime/broken_drive_repair.rs:273` · A stale timer read can repeat a completed Check now or start an automatic pass after Off is acknowledged.
- P2 · `src/runtime/broken_drive_repair.rs:189` · Clock rollback can stretch a one-hour retry to 30 days. A long failed pass can exhaust its backoff before it finishes.
- P2 · `src/runtime/broken_drive_repair.rs:240` · A failed schedule write can leave completed work due again or lose failure backoff.
- P2 · `src/runtime/operator/authority.rs:1314` · Detached manual jobs can start after shutdown begins or be interrupted between commit and publication.
- P2 · `src/application/main/dispatch.rs:2167` · Check now can publish before the API binds. The timer can do the same if startup outlasts its fixed delay.
- P2 · `tests/broken_drive_repair_journey.rs:299` · The journey accepts a failed or deferred Check now and requires Undo to fail, leaving successful served-pack repair and undo unverified.
