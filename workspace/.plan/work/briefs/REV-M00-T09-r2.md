# Brief {{TASK_ID}} - review round 2 of M00-T09, the Hub local gate

## Context
- Repository: `{{REPO}}`, detached at the head of `task/M00-T09-hub-gate`. Diff: `git diff main...HEAD`.
- Criteria: the block "### M00-T09" and the "## Definition of Done" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`.
- Round 1 review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M00-T09/result.md`. Author's round 2 report: `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T09/result.md`.
- Measurement at the same hub sha through the workspace wrapper: `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T02/receipt.md` (cargo check and clippy passed).

## Task
1. Confirm each round-1 required change is fixed, with `path:line`.
2. The author's real `quick` run failed clippy with `fetch_update` suggestions, while M00-T02's clippy through `scripts/dev/run.sh` passed at the same sha. Determine whether `scripts/gate.sh` runs clippy (and cargo generally) with a different toolchain, flags or environment than the DoD commands run through the workspace wrapper; a gate that diverges from the DoD commands is a required change.
3. Check every other criterion as in round 1.

## Constraints
- Read-only; you may read scripts and run `scripts/gate.sh --dry-run quick`; no builds, servers or suites. Cite `path:line`.

## Done when
- summary starts `verdict: approve` or `verdict: changes-required` with numbered required changes, then `reviewed: <head sha>`; the RESULT block is at most 60 lines.
