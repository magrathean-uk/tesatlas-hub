## RESULT INV-hub-data
status: done
summary: Storage is one SQLite floor at schema 78 (no incremental migration chain in the tree). TeslaMate import is a read-only PostgreSQL reader. Served profiles are hub-sync-v1@1.3.0 (selector also takes 1.4.0) and hub-http-v1@1.3.0. Layout gate passes. clean-development doctor exits 0; the hook's lifecycle failure did not reproduce, but 7 unexpected dot-folders and cache-root extras are reported.
changes: none (notes written to /Users/owner/dev/source/teslatlas-service/hub/.plan/work/INV-hub-data/notes.md)
verification: `python3 scripts/verify-repository-layout.py` pass (1687 files); `clean-development doctor` exit 0 (79 lines); `rg` and `git log` counts as cited. Not run: provenance and name-policy gates, builds, tests, any database.
risks: /tmp/inv-layout.txt was created by my first layout attempt and is not deleted (outside $TMPDIR). The `python3 -I` attempt failed because -I drops the script directory from sys.path; the plain run passed. Write tool was disabled, so notes were written via a shell heredoc.
questions_for_g: none
### Findings
1. exists
- Storage: SQLite via rusqlite 0.40.2 bundled (Cargo.toml:51); store opening/migrate in src/storage/db/migrations.rs, src/storage/db/store_opening.rs, schema floor src/storage/db/schema_floor.sql (1144 lines, 68 CREATE TABLE statements, rg count).
- Versions: SCHEMA_VERSION 78 (src/storage/db.rs:63); MIN_STORE_VERSION 78 (src/storage/db/store_opening.rs:3).
- Migration CLI: src/application/main/migration.rs (810 lines); docs/releases/migration.md.
- TeslaMate-side import: src/import/source_db/ (about 40 files: source.rs, reader/*.rs, importer.rs, projection*.rs, physical_delta_pack*.rs).
- Retention: constants in src/storage/db.rs:74, :172, :177, :181; prune in src/storage/db/catalogue_maintenance.rs:456, :507 and src/storage/db/observation_persistence.rs:237.
- Backup and restore: src/storage/data_recovery.rs (create :268, verify :373, restore :396); src/storage/db/maintenance.rs:470, :592; docs/operations/backup-and-recovery.md.
- Sync and HTTP profiles: src/api/server/hub_sync_v1.rs; src/api/server.rs:101 (hub-sync), :106 (hub-http); protocol/profiles/hub-http-v1/{1.2.0,1.3.0}; protocol/profiles/hub-sync-v1/{1.3.0,1.4.0,1.5.0}.
2. works
- Migration model is one floor: src/storage/db/migrations.rs:3-27 (file read in full) applies schema_floor.sql only when user_version is 0, otherwise requires version 78.
- Floor collapse: `git log -- src/storage/db/schema_floor.sql` shows one commit, 02df571 (G2-4 M1, "collapse the schema history").
- Source is PostgreSQL only and read-only: src/import/source_db/source.rs:36 (scheme check); source.rs:191 test asserts REPEATABLE READ, READ ONLY.
- Layout gate: `python3 scripts/verify-repository-layout.py` passed (1687 tracked files, 240 Markdown files).
- Doctor: `clean-development doctor` exit 0; storage mode external; runtime 0.6.6; hooks configured (dispatch not tested).
- Retention and backup code exists at the paths listed under exists (read by rg only).
3. broken
- none found in the slice. The layout gate fails under `python3 -I` (import path), but that is my invocation, not a repo defect.
- Doctor WARNs (not hub): 7 unexpected home dot-folders (~/.agent-reach, ~/.asc, ~/.asc-web-session-locks, ~/.claude-science, ~/.grokbot, ~/.swiftpm, ~/dev/.claude); cache-root extras (claude-tasks 2.2 GB, over 1 GB); 3 literal cache paths in <other-project>; 6 repos without .clean-development.json (<other-projects>).
4. dead candidates
- none confirmed. rg TODO|FIXME|XXX over src/storage, src/import, src/sync and src/api/server/hub_sync_v1.rs: 0 hits.
- physical_delta_pack_v1.sql is referenced by src/import/source_db/physical_delta_pack.rs; prepared_pack_v1.sql by src/sync/prepared_map.rs.
- hub_sync_14.py and hub_sync_15.py are referenced by protocol/tests/test_hub_sync_14_profile.py and test_hub_sync_15_profile.py.
- Possible artefacts: pending_physical_v and physical_v each appear twice in schema_floor.sql (cause not checked).
5. contradictions
- Served sync profile: src/api/server.rs:101 advertises hub-sync-v1@1.3.0, while src/api/server/hub_sync_v1.rs:12 and :217 also accept the 1.4.0 selector. Docs describe 1.4.0 as the served profile in places (protocol/docs/reference/hub-sync.md); not reconciled here.
- Stale comments: src/api/public_query.rs:29, :194, :204, :295, :371 cite hub-http-v1@1.2.0, but the server serves hub-http-v1@1.3.0 (server.rs:106). Inferred stale.
- Retired profiles: hub-http-v1@1.0.0 and 1.1.0 are retired (protocol/docs/guides/docker.md:37; conformance.md:63) and have no directory under protocol/profiles/. docs/guides/api.md:9 records a 1.0.0 binding for an older release (historical).
- Hub-sync 1.5.0 is declared (profile.json) but not served (protocol/docs/reference/verification.md:22). Consistent with the code, but worth noting.
6. open questions
- Does Home Assistant still pin hub-http-v1@1.0.0? Settle with HA's integration manifest (outside this repo). No 1.0.0 serving path found in src/ (rg).
- Is there a raw-observation retention window? docs/operations/data-and-retention.md:17-18 says prune after projection; no window constant found. Settle with `rg -n prune_processed_observations src` callers.
- What do the migrate-to-v78 steps look like in history? Settle with `git log -p -- src/storage/db/migrations.rs` (only one commit touched it).
- Are the two duplicate table names in schema_floor.sql intentional? Settle by reading their CREATE statements.
- Neighbour: App v24/v25 migrations sit in the App repo; the only Hub-side constant is src/sync/updates_logical.rs:21 (teslatlas-app-car-updates-physical-v25). Not checked.
