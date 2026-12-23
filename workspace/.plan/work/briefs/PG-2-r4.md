# Brief PG-2 round 4 - the window rebind caller

<task>
Same worktree and branch (task/PG-2-pg2, head 872866cd; notes /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md; round 3 brief briefs/PG-2-r3.md). The lead's lane: the library does not compile: `src/storage/db/import_finalization/window_rebind.rs:325` calls `restated_import_drives_in_transaction` with 4 arguments; round 3 gave it a fifth (`src/storage/db/import_seam_ahead.rs:1218`, a map of stored drive rows). One outcome: the window rebind passes what its own transaction sees (the same snapshot rule as the hand-back: the rows it plans against), with a test or a reasoned note that the rebind's restatement is unchanged on a quiet store; then round 3's acceptance holds.
</task>

<scope>
Files: round 3's files plus `src/storage/db/import_finalization/window_rebind.rs` (this call site only). If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Round 3's: the two new `pg2_` tests and the earlier five pass; `handback`, `seam_physical_route_`, `import_seam`, `design_later_60_`, `kept_archive`, `live_delta_`, `rebind` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 5 lines.
</output>
