# Brief {{TASK_ID}} - other-vendor validation of the import seam design before it is built (read-only)

## Context
- The design under review: `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM/design.md` (150 lines) and its summary `result.md` beside it. It replaces an implementation that failed review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T10/result.md` and `findings.md`.
- Hub code is read at branch `task/M03-T10-apply-import-seam` (f73f835) and at `main` with `git -C /Users/owner/dev/source/teslatlas-service/hub show` and `grep` only. The sync profile the App is built against is frozen (`hub-sync-v1@1.4.0`, `/Users/owner/dev/source/teslatlas-service/.plan/ARCHITECTURE.md`). The App's Rust core is at `/Users/owner/dev/source/teslatlas-service/app/teslatlas-core` and the TypeScript SDK at `hub/sdk-typescript`, both readable.
- Goal line: "Import cutoff to own collection and back loses and duplicates nothing" (M03 Definition of Done, `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`). Rule 1 (DEC-070): no TeslaMate source is opened.
- You are the other vendor, in a fresh context. Seven tasks will be built from this design, so a flaw found now is cheap.

## Task
1. Try to break the design. For each of its choices (Hub rows allocated from 2^52+n per vehicle and table; ownership read from the id; a `collection_coverage` table in the store; schema v80 renumbering older Hub rows with a tombstone and an upsert each; the plan applied before packs are written) give a concrete scenario where a drive, charge, charge sample or position is lost, doubled or shown to a client under two ids, or say that you found none: replay, a later import from a newer snapshot, a source that rewrites or deletes a row, a row across a window edge, an inherited open session, two windows, publication between windows, backup and restore onto a new host, a restore of a backup taken with a window open, the v80 migration interrupted half way, a client that synced before v80.
2. Ids at 2^52 and above: confirm against the App core, the TypeScript SDK, the Home Assistant package and the pack formats that nothing parses ids as 32-bit, as a double losing precision, as dense, or merges vehicles by bare id; list every place that would break with path:line.
3. The v80 migration: is it safe on the household store (millions of positions), restartable, and correct for clients that already hold the old ids.
4. The task order and the split: anything that cannot be built or tested in the stated order, and any missing task.
5. A simpler design that meets the goal line, if you see one, in ten lines.

## Constraints
- Read-only. No builds, no test runs, no git writes. Write no code. No VINs, addresses, coordinates or credentials.

## Done when
Finish with this block and nothing after it (at most 60 lines):
```
## RESULT {{TASK_ID}}
status: done | partial | blocked
summary: verdict: build as designed | build with changes | do not build
  <up to 4 lines>
changes: none
verification: <what you read>
risks: <up to 3>
questions_for_g: none
### Findings
<numbered; each blocking or non-blocking, with path:line or the design section, and the required change>
```
