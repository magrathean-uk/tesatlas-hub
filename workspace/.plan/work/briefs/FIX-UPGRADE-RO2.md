# Brief FIX-UPGRADE-RO2 - the app's Start preflight answers on the previous schema

<task>
New branch task/FIX-UPGRADE-RO2-ro2 from task/FIX-UPGRADE-RO-ro (6e81ab76, which makes the start-up set-up checks admit any supported older schema). Remaining defect, seen on G's Hub (schema 82) with the 6e81ab76 build: the `preflight` verb (the Mac app's Start, src/platform/start_preflight.rs:100) answers "Hub data is unavailable: unsupported hub schema version 82", because it opens with `HubStore::open_read_only`, whose admitted set (src/storage/db/store_opening.rs, the check after `admit_store_version`) is the head, 78, 79 and 80 only; `hub_is_never_configured` (src/platform/macos_launch_agent.rs:109) has the same open. After an app update with the service stopped, Start refuses until something migrates the store. Outcome: on a set-up Hub at the previous heads, `preflight` answers as it does at the head.
</task>

<instructions>
1. The comment above that check says a store below the head lacks only parts no read-only route reads, but the code admits only listed versions. From the migrations, state in notes what rungs 81, 82 and 83 add. If no read-only route reads them (preflight, readiness check, configured and published vehicles, credential status and selected-credential decision, the status and diagnosis lanes), admit 81 and 82 in the general read-only set and correct the comment. If some route does read them, leave the general set and open with the migration-candidate opener only in `start_preflight` and `hub_is_never_configured`, after showing each of their reads is valid at 81 and 82.
2. Tests: a set-up v82 store and a v81 store, each with a marker and a configured vehicle, give the same `start_preflight` answer as the head store would (not an unsupported-schema refusal); a newer schema, a wrong application id and a v77 store still refuse. The v82 case must fail on 6e81ab76.
3. If the fix needs files beyond store_opening.rs, start_preflight.rs, macos_launch_agent.rs and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/r2$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, store_opening, migration, upgrade_start_checks, start_preflight and service_cli (each more than zero tests, all pass; if a filter matches none, name the filter that covers that code instead). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md with the rung findings and the new tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>
