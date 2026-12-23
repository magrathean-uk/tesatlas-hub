# Brief PG-2 round 2 - it compiles and its tests pass

<task>
Same worktree and branch (task/PG-2-pg2, head 7437cd5d; notes /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md; brief /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/PG-2.md). The lead's lane: the library does not compile: `src/storage/db/physical_v3_admission.rs:1091` calls `import_seam_ahead_of_packs` with 5 arguments, but round 1 changed it to take 6 (`src/storage/db/import_seam_ahead.rs:114`), and the closure's `run` type cannot be inferred. One outcome: the branch compiles and meets round 1's acceptance (the `pg2_` tests and the regression filters pass).
</task>

<scope>
Files as round 1: `src/storage/db/import_seam_publication.rs`, `src/storage/db/import_seam_ahead.rs`, `src/storage/db/physical_v3_admission.rs`, `src/storage/db/tests/pg2_consistent_reads.rs`, `src/storage/db/tests.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`pg2_` (more than zero tests), `handback`, `seam_physical_route_`, `import_seam`, `design_later_60_`, `kept_archive`, `live_delta_` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 5 lines.
</output>
