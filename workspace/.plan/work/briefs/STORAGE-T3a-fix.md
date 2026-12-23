# Brief STORAGE-T3a fix - make the repair pass clippy and one test

<task>
Same worktree and branch (task/STORAGE-T3a-t3a at 43bd04e3). The lead's verification log is /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-r2-lead/job/log.txt with details in /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-r2-lead/out/clippy.log and t-frozen_base_.log. Outcome: the six clippy errors are gone (needless borrows in src/storage/db/physical_v3_admission.rs near line 769 and the others the log lists) and the test `frozen_base_census_json_has_no_frozen_class_until_a_record_exists` passes. It fails with `reclaim: PublicationGateBusy` at src/storage/db/tests/frozen_base.rs:682: find whether the test holds the gate itself (fix the test) or the product code leaks a gate (fix the code and say so). No behaviour change beyond that.
</task>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-fix-check-N -- <lane command>` awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`. If no slot: commit and report `status: done-unverified`.
</instructions>

<acceptance>
`cargo clippy --locked --all-targets -- -D warnings` passes and `cargo test --locked --lib frozen_base_` passes with 14 or more tests. One commit with pathspecs. End with the RESULT block, at most 8 lines.
</acceptance>
