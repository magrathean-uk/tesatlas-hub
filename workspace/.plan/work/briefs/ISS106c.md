# Brief ISS106c - swap to the fresh base and recover end to end

<task>
New hub worktree from task/ISS106b-b (60bdb535: integ/20261121d plus ISS106a, which keeps the collector up and records a rebase request, and ISS106b, which builds a verified fresh base from the fold of the served lineage; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md and /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md). Last of three serial tasks for issue #106 (design /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md: "Decisions", "Mechanism", "Crash table" and the ISS106c entry). One outcome: the issue's proof passes: fill, refuse, restart, rebase, and the reclaimed mutation publishes once as delta 1 on the new base.
</task>

<scope>
Files: `src/storage/db/v2_lineage_rebase.rs`, `src/storage/db/import_finalization/lineage_retirement.rs`, `src/runtime/operator/authority.rs`, their tests. ISS106b's notes say the swap must reserve the sequence number and add the import hold-off. Another writer (M03-T27d) is changing `import_finalization/base_publication.rs` and `import_publication.rs`; stay out of those. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106c-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `design_later_106_c_` (more than zero tests): the issue's scenario end to end; the old lineage retained as a checkpoint until expiry; coverage, seam links, materialised rows and other mutations unchanged; a crash at each crash-table row reopens to a complete old or new lineage and one publication; a head moved between prepare and swap refuses and retries; a pre-takeover import succeeds on the new base and an unchanged import answers unchanged; a pending #60 intent withholds; an import base replacement on this vehicle is still refused by the unplanned-seam guard; an oversized refusal is not retried after restart. Still passing: `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit`, `live_delta_`, `retired_lineage`, `seam_physical_route_`, `handback`, `design_later_60_`, `import_state_compaction_`, `design_later_106_a_`, `design_later_106_b_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/ISS106c/notes.md: the swap transaction, the crash points, what the review should check. End with the RESULT block, at most 8 lines.
</output>
