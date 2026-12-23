# Brief ISS106b - an exact fresh base from the fold of the served lineage

<task>
New hub worktree from task/ISS106a-a (6c68984c: integ/20261121d plus ISS106a, which keeps the collector up at a full compatibility lineage and records a rebase request; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md). Second of three serial tasks for issue #106 (design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md, sections "Decisions", "Mechanism", "Crash table" and the ISS106b entry). One outcome: `build_v2_lineage_rebase` yields a verified candidate base whose decoded rows equal the fold of the served lineage, or a distinct refusal; nothing served changes (the swap is ISS106c).
</task>

<scope>
Files: `src/storage/db/v2_lineage_rebase.rs`, `src/sync/hub_pack/lineage_fold.rs` (new), `src/sync/hub_pack/validation_helpers.rs`, `src/storage/db/errors.rs`, their tests, and `provenance-manifest.json` if the existing globs do not cover the new file. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. ISS106a's last test fix is not yet re-run by the lead; keep your change in the files above so a repair to ISS106a stays easy to take.
</instructions>

<acceptance>
New filter `design_later_106_b_` (more than zero tests): the rig's fold equals an independent test applier, with imported positions and charges present; upserts and tombstones across import and collector deltas; a V1-schema base pack; a conflicting context row refused; lowered limits give `LineageRebaseOversized`; a damaged pack refused; the catalogue identical after every case; the same fold with the kept directory and #60 captures removed (the post-takeover state). Still passing: `live_delta_`, `kept_archive`, `design_later_60_`, `every_reachable_error_display`, `design_later_106_a_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md: the fold rules, the refusals, what ISS106c calls. End with the RESULT block, at most 8 lines.
</output>
