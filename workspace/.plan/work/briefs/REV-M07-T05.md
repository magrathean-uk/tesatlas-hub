# Brief {{TASK_ID}} - review M07-T05 (prepared-result invalidation) before merge

## Context
- Placement: read-only, detached at commit `f2ac451` on `task/M07-T05-prepared-invalidation` in the hub repository (public), rebased on `main` (`c30684a`).
- Criteria: the block "### M07-T05" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md` and the M07 Goal. Served contracts per DEC-005 (`hub-sync-v1@1.3.0` and `1.4.0`); published profiles must not change.
- Writer evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T05/result.md`. The writer was Codex with no compile feedback. The coordinator runs `cargo test --locked --lib journey6_invalidation` outside the sandbox; its log is `.plan/work/M07-T05/coord-test.log`, if finished.
- You are the other family.

## Task
1. Correctness: a correction or deletion invalidates every prepared result that used the changed data, and only those. A restore-generation change invalidates all of them. Check each invalidation point the writer names (`src/sync/prepared_map.rs` at :1159, :1189, :1213, :1256, :1273 and :1299) and look for a write path that changes stored data without invalidating, such as import, collection, geofence or terrain edits and deletions.
2. Clients apply data and invalidations before matching, on both served profiles, without any wire change to the published 1.3.0 and 1.4.0 contracts.
3. The test `journey6_invalidation` really exercises correction, deletion, restore-generation change and pinned lineage bindings, and would fail without the fix.
4. Concurrency and persistence: no lost invalidation across a restart or a concurrent write, and no stale result served between a commit and its invalidation.
5. The doc fix in `docs/development/v7/live-sync-wire.md` (item 13) is correct.

## Constraints
- Read-only. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: f2ac451`.
- Each finding gives file:line, the problem and the required fix.


## Round 2 (last review round)
- Review commit `7ef26be` (round 2 of the writer). Your round-1 notes are in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T05/notes.md`. Coordinator test log: `.plan/work/M07-T05/coord-test-r2.log`. Confirm F1 and the note are fixed, and check only the changed lines for new defects. The summary's `reviewed:` line names `7ef26be`.
