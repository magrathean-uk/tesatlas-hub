# Brief REV-M07-T05 - review M07-T05 (prepared-result invalidation) before merge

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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T05

## RESULT REV-M07-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
