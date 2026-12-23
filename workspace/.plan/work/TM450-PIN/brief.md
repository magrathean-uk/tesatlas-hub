# TM450-PIN round 2 - the real v4.5.0 migration set, then the live co-check

Same worktree and branch as round 1. Read DAY-RULES.md (lane label tesatlas-TM450-PIN) and
/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/TM450-PIN.md for limits, and your round 1 progress and notes.

## Correction
Round 1's evidence was wrong. The updated source database (read-only copy taken 19 Nov
13:27 GMT after the source moved to v4.5.0) has 108 migrations, newest 20261102130000:
- full ordered list: /Users/owner/dev/source/teslatlas-service/.plan/work/TM450-PIN/source-migrations-v4.5.0.txt
- schema delta against the v4.4.0 copy: /Users/owner/dev/source/teslatlas-service/.plan/work/TM450-PIN/schema-delta-v4.5.0.txt
  (one new table, terrain_elevation_queue (drive_id PK, FK to drives ON DELETE CASCADE,
  attempted_at); no change to any relation or enum the Hub reads).

## Task
1. Make the v4.5.0 reviewed set: 108 migrations, newest 20261102130000, its set hash computed
   with the Hub's own hashing from that list (add a test that pins it). G asked to require
   4.5.0: it becomes the one admitted set (MIN_SUPPORTED_MIGRATION and MAX_VALIDATED_MIGRATION
   20261102130000); v4.4.0 is kept only as legacy provenance like v4.2.0, so a 4.4.0 source is
   refused as a legacy migration with the existing upgrade wording. Update docs and comments
   (one reviewed new table, not read by the Hub; elevation backfill note stays).
2. Confirm the probe does not trip on the new table; add or adjust the schema tests.
3. Lane: check, focused tests, clippy, four gates; app tests once (exit 75 is NOT RUN). Commit.
4. Live co-check on the restored copy (PostgreSQL 18 cluster
   <local-database-cluster>,
   <local-database-access>, token data excluded): start it with
   /opt/homebrew/opt/postgresql@18/bin/pg_ctl -D <cluster> -l <cluster>/postmaster-stdout.log -w start,
   run the built Hub's source check, then a full import into a new scratch Hub data folder
   under /Volumes/4TB/dev/lab/teslatlas-v7/tm450-cocheck/ (never the installed Hub's data), all
   through the day lane. Record compatibility, import outcome and row counts (counts only,
   never row values, positions or addresses). Stop the cluster afterwards.
5. Round 2 section in notes.md. RESULT block. Never end your turn while a lane job runs.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TM450-PIN

## RESULT TM450-PIN
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/TM450-PIN/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/TM450-PIN/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label TM450-PIN -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
