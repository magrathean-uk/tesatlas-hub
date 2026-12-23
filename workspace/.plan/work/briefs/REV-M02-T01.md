# Brief {{TASK_ID}} - review the M02-T01 token-guard and collection-window design sheet

## Context
- Placement: read-only. Workspace: `/Users/owner/dev/source/teslatlas-service` (private). Hub source: its `hub/` checkout (public; read only).
- Under review: `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/design.md`, frozen at workspace commit d27fdf560127f404f3e624155f01f14730e38773 with sha256 cd587d7ff23f8be10ea029cb01f6893212017adf3b5ed8fdd36f388bde0d4c71. Check the hash first. If it does not match, the verdict is changes-required with that as the only change.
- Criteria: the block "### M02-T01" in `.plan/milestones/M02-token-guard.md`, plus that file's header, Goal and Definition of Done. G's rule is DEC-001 in `.plan/DECISIONS.md`. The clean-room rule is in `.plan/ARCHITECTURE.md` Conventions.
- Author's report: `.plan/work/M02-T01/result.md`.

## Task
1. Check the `path:line` claims in design.md against `hub/`: all of section 1 (entry points) and at least 15 others. List each one that is wrong or stale.
2. Completeness: search hub for every path by which a TeslaMate (source) credential, its encryption key or a decrypted token could enter, be stored, loaded, used or refreshed. Cover import, config, CLI, runtime, backup restore, migrations, the macOS app and scripts. List every path the sheet misses.
3. Soundness:
   - Can any refusal be bypassed by a flag, environment variable, config key, confirmation, restore of an older backup or a migration?
   - Do windows have a hard expiry that survives restart and wall-clock changes, never extend silently, and hand back correctly?
   - Is the one-collector mechanism sound for this Mac plus the macOS 13 guest?
   - Is the refresh fence one rule for Legacy and Fleet?
4. Clean-room: the sheet quotes no code. Any code fence or verbatim source line is a finding.
5. Split: the T02, T03 and T04 file lists are disjoint and cover every change the sheet requires, and the test filters match the M02 DoD.
6. Rule on the author's three risks: bin-target tests, the `docs/releases` doc-check hit, and the macOS app reading the source key over SSH. For each, agree or disagree and give a concrete fix.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. Use cheap commands only (`rg`, `ls`, `git log`, `git show`): no builds, servers or tests. Never open `.env` files or credential stores, and never print secrets.
- Give each required change as `path:line` (in design.md or hub), the problem and the fix.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: d27fdf560127f404f3e624155f01f14730e38773`.
- Findings hold, in this order: the claim check (counts and wrong claims), missed entry points, bypasses, clean-room hits, split issues and your rulings on the three risks. Longer material goes to `{{WORK_DIR}}/notes.md`.
