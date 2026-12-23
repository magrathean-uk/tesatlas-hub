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
