# Brief VAL-M03-SEAM - other-vendor validation of the import seam design before it is built (read-only)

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
## RESULT VAL-M03-SEAM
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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT VAL-M03-SEAM

## RESULT VAL-M03-SEAM
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/VAL-M03-SEAM/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/VAL-M03-SEAM/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label VAL-M03-SEAM -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
