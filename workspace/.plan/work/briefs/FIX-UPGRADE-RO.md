# Brief FIX-UPGRADE-RO - an updated Hub starts on the previous schema

<task>
New branch task/FIX-UPGRADE-RO-ro from hub main fca169df. Real defect on G's Hub: its catalogue is at schema 82; the build at 4173bbbd (head 83, same on main) refused to start with "this Hub was set up before (hub-setup.json), but its catalogue hub.sqlite is empty or unreadable", every 30 s, before the migrations phase. Cause: `setup_marker::check_catalogue` (src/storage/setup_marker.rs:141) opens the catalogue with `HubStore::open_read_only`, whose admitted versions (src/storage/db/store_opening.rs:597-603) are 83, 78, 79 and 80 only; 82 gives `UnsupportedSchema(82)`, mapped to `CatalogueUnreadable`. Any update across a rung from a store outside that set fails the same way. Outcome: a set-up Hub at any supported older schema passes the start-up checks and migrates to the head.
</task>

<instructions>
1. The checks that run before migrations on the start path (`check_catalogue`, `check_unmarked_catalogue`, and any other read-only open between the lifetime lock and the migrations phase) open the catalogue in the migration-candidate mode (`preflight_standalone_schema_read_only` semantics: any version from MIN_STORE_VERSION to SCHEMA_VERSION, still refusing a wrong application id, a newer schema and an unreadable file). They read only the installation id. Keep the explicit set of the other read-only routes as it is.
2. Tests: (a) for every version from MIN_STORE_VERSION to SCHEMA_VERSION - 1 that the existing migration fixtures can build, a catalogue with a matching setup marker passes `check_catalogue`, and the real start path (or the narrowest function that runs the setup check then the migrations) brings it to the head with its installation id unchanged; at least 82 and 81 must be covered, and the 82 case must fail on fca169df; (b) a wrong installation id, an empty file, a newer schema and a missing catalogue still refuse with their existing errors.
3. If the fix needs anything beyond the setup-marker module, the store-opening module and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/ur$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, fresh_install_journey, store_opening and migration (each more than zero tests, all pass). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO/notes.md naming the new tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>
