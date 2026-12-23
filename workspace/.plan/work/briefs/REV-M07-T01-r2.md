# Brief {{TASK_ID}} - re-verify the corrected M07-T01 decision

## Context
- Your working directory is a frozen snapshot of the public hub repository at its main head.
- Corrected findings, revision 2 (read only): `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/result.md`.
- The round-1 review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T01/result.md`.

## Task
1. For each round-1 item marked refuted or unclear, state whether revision 2 now matches the code, with `path:line`.
2. Check that Option A and Option B are each stated accurately, with their consequences for App v7 and the Hub plan; name factual errors only, not preferences.

## Constraints
- Read-only; no builds, servers or test suites; cite `path:line`, never paste code.

## Done when
- summary starts `verdict: approve` when every corrected fact matches the code and both options are stated accurately, otherwise `verdict: changes-required` listing each error; then `reviewed: <hub head sha>`. The RESULT block is at most 40 lines.
