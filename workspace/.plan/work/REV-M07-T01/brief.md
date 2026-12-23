# Brief REV-M07-T01 - verify the M07-T01 profile findings before G rules on them

## Context
- Your working directory is a frozen snapshot of the public hub repository at its main head.
- Findings to verify (read only): `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/result.md`, written by a Claude worker.
- Ruling under test: DEC-003 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.

## Task
For each claim, answer confirmed, refuted or unclear with `path:line` evidence from this snapshot:
1. The verdict for each of hub-http-v1 1.2.0 (retired), 1.3.0 (served), and hub-sync-v1 1.3.0 (served), 1.4.0 (served), 1.5.0 (candidate, not served).
2. The DEC-003 answer: a 1.4.0 client at the current head gets a no-op; one head behind gets only the changed rows; two or more heads behind, or with no built or an expired delta, gets the full history again.
3. The signing-keys response always names hub-sync-v1@1.3.0 (decision.md cites `src/api/server.rs:2020`) while the 1.4.0 schema requires 1.4.0, so a strict 1.4.0 client rejects it.
4. Three further claims of your choice from decision.md's stale-claims list.
Then name anything decision.md misses that would change the choice between freezing hub-sync-v1 1.4.0 and building 1.5.0 for App v7.

## Constraints
- Read-only; no builds, servers or test suites; cite `path:line`, never paste code.

## Done when
- summary starts `verdict: approve` when claims 1 to 3 are confirmed, otherwise `verdict: changes-required` naming each refuted or unclear claim, then `reviewed: <hub head sha>`.
- The RESULT block is at most 60 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T01

## RESULT REV-M07-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
