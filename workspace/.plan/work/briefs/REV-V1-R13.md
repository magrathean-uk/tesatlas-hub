# Brief {{TASK_ID}} - focused other-family check of V1 round 13's product change (DEC-048 rule; DEC-050 item 3)

## Context
- Placement: the workspace checkout, read-only except `{{WORK_DIR}}/`. V1 snapshots: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-4/snapshot` (before) and `round-5/snapshot` (after, tree 427a059eb2a0...). Diff them, excluding target. Six files changed: `platform/private_directory.rs`, `platform/hub_user_process.rs`, `auth/credential_vault.rs`, `auth/credential_vault/fixtures.rs`, `auth/credential_vault/tests.rs` and `collection/collector/tests/supervised_fix2.rs`.
- The writer's disposition: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`, entry `DEC-050.3` under `review_finding_dispositions`. The cause is a transient macOS refusal in the private-directory ACL check, behind the rare `credential_store_unavailable` fixture-open failure. The repair, at `private_directory.rs:792`, retries the exact refusal up to three times on the same held directory, then runs an independent ACL verification. Spec: C10 r11 and C5 in `.../m2v1g/inputs/`; rulings DEC-020, DEC-045 and DEC-050 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- The writer was Codex; you are the other family.

## Task
1. Security lens on the retry:
   - can it accept a directory whose ACL or ownership is actually unsafe;
   - can it retry on any error other than the exact transient refusal;
   - does it hold the same directory descriptor, so there is no path race or TOCTOU;
   - is it bounded;
   - does the independent verification check the same properties as the original check;
   - is the retry visible in logs without secrets.
2. Correctness: `hub_user_process.rs` and `credential_vault.rs`. What changed, and does any production behaviour change beyond the retry? Are the DEC-045 open-once rules still intact?
3. Tests: `credential_vault/tests.rs:216` proves the retry. The `supervised_fix2.rs` change is test-only.
4. `{{WORK_DIR}}/findings.md`: numbered findings with path:line, each marked blocking or not.

## Constraints
- Read-only. No builds or git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 427a059eb2a0`.
