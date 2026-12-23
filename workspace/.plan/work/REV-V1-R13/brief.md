# Brief REV-V1-R13 - focused other-family check of V1 round 13's product change (DEC-048 rule; DEC-050 item 3)

## Context
- Placement: the workspace checkout, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-V1-R13/`. V1 snapshots: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-4/snapshot` (before) and `round-5/snapshot` (after, tree 427a059eb2a0...). Diff them, excluding target. Six files changed: `platform/private_directory.rs`, `platform/hub_user_process.rs`, `auth/credential_vault.rs`, `auth/credential_vault/fixtures.rs`, `auth/credential_vault/tests.rs` and `collection/collector/tests/supervised_fix2.rs`.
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
4. `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-V1-R13/findings.md`: numbered findings with path:line, each marked blocking or not.

## Constraints
- Read-only. No builds or git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 427a059eb2a0`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-V1-R13

## RESULT REV-V1-R13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-V1-R13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
