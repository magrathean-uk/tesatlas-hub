# Brief STORAGE-T3b round 2 - bring the takeover lane onto the repaired frozen base

<task>
Same worktree and branch (task/STORAGE-T3b-t3b at 6d4cef5d). The branch was built on the first version of STORAGE-T3a; T3a has since been repaired after review (per-table row ownership, rule `hub-id-range/v2`, an integrity value on the record, raw-bytes value read). Outcome: this branch contains the repaired T3a and uses its one ownership function, and its own tests still pass.
</task>

<instructions>
1. `git merge task/STORAGE-T3a-t3a` (a merge commit; never rebase). Resolve conflicts keeping both sides' intent; T3a's side wins inside `src/storage/db/frozen_physical_base.rs` and `src/storage/db/catalogue_maintenance.rs`.
2. In `src/import/source_db/importer/physical_takeover.rs` delete the local `takeover_row_is_hub_owned` and call `crate::db::frozen_row_is_hub_owned` instead (signature in /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md, the appended round 2 table). Keep the per-table count check. If a test fixture built a frozen record by hand, give it the new integrity value through T3a's constructor rather than hand-writing JSON.
3. Nothing else changes: no new behaviour, no edits to T3a's files beyond the merge.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3b-r2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report `status: done-unverified` with the commands not run. Never push, merge into main or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings`, `cargo test --locked --lib` with the filters takeover_lane_, frozen_base_, handback, seam_physical_route_, design_later_60_, kept_archive (each more than zero tests). The four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append two lines to /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md (what changed). End with the RESULT block, at most 8 lines.
</output>
