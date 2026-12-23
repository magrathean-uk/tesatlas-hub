# Brief ISS106b round 2 - clippy clean and the two failing fold tests

<task>
Same worktree and branch (task/ISS106b-b, head ca93afeb; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md). The lead's lane compiled it: check passes; `live_delta_` 5, `kept_archive` 23, `design_later_60_` 12 and `every_reachable_error_display` 27 pass; `design_later_106_b_` 5 pass and 2 fail; clippy `-D warnings` fails twice. One outcome: clippy is clean and all seven `design_later_106_b_` tests pass, each failure fixed where it is wrong (code or test), with the reason in your notes:
1. clippy: fields `vehicle_id` and `binding` are never read (`src/storage/db/v2_lineage_rebase.rs:269`); useless conversion to the same type (`src/storage/db/tests/lineage_rebase_fold.rs:633`).
2. `design_later_106_b_a_schema_2_0_base_folds_with_source_defaults` panics at lineage_rebase_fold.rs:358, "fixture base catalogue: LineageCatalogConflict" (your round-1 risk: the store may not accept a multi-pack 2.0 base as the fixture builds it).
3. `design_later_106_b_upserts_and_tombstones_across_import_and_collector_deltas` panics at lineage_rebase_fold.rs:890, left Number(33) right 44: decide whether the fold or the expectation is wrong from the design's fold rule (base packs then deltas, last mention wins, tombstones remove) and fix that one.
ISS106a's early-request test fix (784129f2 on task/ISS106a-a) is not in your base; `design_later_106_a_` may still show its known failure here; ignore it.
</task>

<scope>
Files as round 1: `src/storage/db/v2_lineage_rebase.rs`, `src/sync/hub_pack/lineage_fold.rs`, `src/sync/hub_pack/validation_helpers.rs`, `src/storage/db/errors.rs`, `src/storage/db/tests/lineage_rebase_fold.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106b-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_b_` 7 of 7; `live_delta_`, `kept_archive`, `design_later_60_`, `every_reachable_error_display` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md. End with the RESULT block, at most 6 lines.
</output>
