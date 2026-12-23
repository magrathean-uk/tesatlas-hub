# Brief {{TASK_ID}} - design sheet for the import seam after a failed review (read-only, no code)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `{{WORK_DIR}}/`. Hub code is read at branch `task/M03-T10-apply-import-seam` (f73f835) with `git -C /Users/owner/dev/source/teslatlas-service/hub show` and `grep` only; never change any checkout's HEAD, index or branch. The hub repository is public. Rule 1 (DEC-070): no TeslaMate source is opened; its documented schema and behaviour are fair inputs.
- Goal line (M03 Definition of Done): "Import cutoff to own collection and back loses and duplicates nothing". Blocks `### M03-T04`, `### M03-T05` and `### M03-T10` in `.plan/milestones/M03-import.md`.
- What exists: M03-T04 (plan, a046ff1) and M03-T10 (applied in the store, f73f835; clashing source ids become 2^50+id). Reports: `hub/.plan/work/M03-T04/result.md` and `notes.md`, `hub/.plan/work/M03-T10/result.md`.
- The review that failed it: `.plan/work/REV-M03-T10/result.md` and `findings.md` (7 blocking, 5 non-blocking). Its findings are evidence: confirm the important ones against the code before building on them.
- Constraints that do not move: the sync profile the App is built against is frozen (`hub-sync-v1@1.4.0`; see `.plan/ARCHITECTURE.md`); the source is read-only and never written back; rows the Hub collected in a window are the Hub's; `.plan/archive/MASTER_PLAN.md` rows "Migration" and "History" (search those words) are owner decisions; a schema change is allowed when it is the sound answer, but must be named with its migration and its effect on backups, restore and the frozen profile.

- Extra notes (they take precedence over the task list below where they differ): {{NOTES|none}}

## Task
Write `{{WORK_DIR}}/design.md` (at most 150 lines, plain UK English, path:line references, no code beyond names and one-line signatures) that settles:
1. Identity: how imported rows and Hub-collected rows get ids that can never clash, are stable across replays and later imports, and are the same id everywhere a reader sees them (store, packs, sync, tombstones, exports, backups, the collector's id allocation). Compare at least two approaches (the current numeric offset; a separate id space or origin marker; any better one) against the frozen profile, and choose one.
2. Ownership: the signal that says a stored row came from the import or from the Hub, stable across relabel, source rewrites and deletions.
3. The cutoff: where the handed-back window intervals live so that a restore, a new host and a later import all see them; store or backup or refusal, with the consequence of each, and one choice.
4. Charges, charge samples and positions: the same rules as drives, including a row that straddles a window edge and a session the Hub inherited from an open import.
5. What of M03-T04 and M03-T10 stays, what changes and what is removed.
6. The build order: the smallest list of tasks, each about 90 minutes for one writer, each with its files, its focused tests (named scenarios, including the review's missing ones: replay after a clash, a row across a window edge, publishing between two windows, restore, charge supersession, sync ids against pack ids) and a verify command; mark which are risk:high (schema) and which can run in parallel. Say where M03-T05 (later imports are incremental) fits.
7. Open points that only the owner can decide (product behaviour, not code), if any, each with a recommendation. Expect none or one.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds, no test runs, no git writes. No VINs, addresses, coordinates or credentials. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 40 lines):
```
## RESULT {{TASK_ID}}
status: done | partial | blocked
summary: <the chosen answer to points 1 to 3 in one line each, then the task list as ids and titles>
changes: {{WORK_DIR}}/design.md
verification: <what you read and confirmed>
risks: <up to 3>
questions_for_g: <product behaviour only, with a recommendation, or none>
```
