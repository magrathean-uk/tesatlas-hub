# Brief {{TASK_ID}} - independent review of {{TASK}} at {{SHA}}

## Context
- Repository `{{REPO}}`, frozen commit `{{SHA}}` (branch `{{BRANCH}}`). Review `git diff {{BASE|main}}...{{SHA}}` only.
- Criteria: the block "### {{TASK}}" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/{{MILESTONE}}`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: {{RUNS|none}}. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: {{FOCUS|the block's acceptance lines}}.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `{{WORK_DIR}}/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `{{WORK_DIR}}/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: {{SHA}}`.
