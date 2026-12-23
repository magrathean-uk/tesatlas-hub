# Brief PG-2-last fixture - the rollback test's setup

<task>
Same worktree and branch (task/PG-2-pg2, head 34384871). The lead's lane: check and clippy pass; `pg2_` 9 of 10, `handback` 62 of 63, and `seam_physical_route_` 16, `import_seam` 135, `design_later_60_` 12, `kept_archive` 23, `live_delta_` 5, `rebind` 5 pass. The one failure is the new test's setup, not the product: `pg2_handback_seam_the_applied_store_would_replan_rolls_back` panics at `src/storage/db/tests/pg2_consistent_reads.rs:451`, "the prior import listed drive 5: FOREIGN KEY constraint failed". One outcome: the fixture inserts what the foreign key needs (or lists the drive the way the importer does), the test proves the held-to-packed rollback, and nothing outside the test changes.
</task>

<scope>
Files: `src/storage/db/tests/pg2_consistent_reads.rs` only. If the case cannot be built without a production change, stop and report `status: blocked` with the evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`pg2_` 10 of 10 and `handback` pass; clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 4 lines.
</output>
