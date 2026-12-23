# Brief FIX-UPGRADE-RO2b - finish the older-schema Start preflight

<task>
New hub worktree from task/FIX-UPGRADE-RO2-ro2 (eb7d7e4c, on main 6e81ab76). That branch makes the app's Start preflight (`src/platform/start_preflight.rs`) and the never-configured check (`src/platform/macos_launch_agent.rs`) open the catalogue as a migration candidate, so a set-up Hub at schema 81 or 82 answers as it would at the head; the earlier brief is /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/FIX-UPGRADE-RO2.md and its notes are /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md. Its one lane entry had one failure, `migration_final_snapshot_after_initial_base_is_servable`, which passed in the full suite of 6e81ab76. One outcome: the branch meets the earlier brief's acceptance, with that test explained: either RO2 causes it and you fix it, or it fails on 6e81ab76 too (run it there by exact name, five times each head) and you record the evidence.
</task>

<scope>
Files: as the earlier brief (store_opening.rs, start_preflight.rs, macos_launch_agent.rs and their tests). If the test's cause lies elsewhere, stop and report `status: blocked` with file and line and the evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR (`export TMPDIR=/private/tmp/r2b$$; mkdir -p "$TMPDIR"` inside the lane command). Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO2b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). For the 6e81ab76 runs use a detached `git worktree add` under /Volumes/4TB/dev/worktrees/hub/RO2b-base and remove it afterwards. Never push, merge or switch branches.
</instructions>

<acceptance>
As the earlier brief: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, store_opening, migration, upgrade_start_checks, start_preflight and service_cli (each more than zero tests, all pass), four repository gates; plus the five-and-five runs of the named test. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md: the cause and the evidence. End with the RESULT block, at most 6 lines.
</output>
