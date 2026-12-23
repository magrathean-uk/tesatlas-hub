# Brief {{TASK_ID}} - verify the M07-T01 profile findings before G rules on them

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
