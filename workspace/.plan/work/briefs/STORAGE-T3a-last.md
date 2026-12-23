# Brief STORAGE-T3a last fix - two residual re-check gaps, no further review

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/STORAGE-T3a, branch task/STORAGE-T3a-t3a at d81d2e71. Close findings 4 and 5 of /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-STORAGE-T3a/findings.md, nothing else:
4. The encrypted backup's gated snapshot (src/storage/data_recovery/encrypted_backup.rs around lines 1116-1137) copies the catalogue without validating frozen records in the copy. Validate them in the copied catalogue with the existing strict reader before the snapshot is authenticated and published; a damaged record refuses the backup. Test: a canonical one-digit change made after preflight and before the snapshot is refused.
5. A frozen row with a canonical key and invalid UTF-8 in its TEXT value fails `row.get::<_, String>` (src/storage/db/frozen_physical_base.rs around 325-332) as `StoreError::Query` and aborts doctor. Read the value as bytes and map a decoding failure to the keyed `FrozenPhysicalBaseInvalid` error so doctor still prints its report. Test it.
</task>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry: `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-last-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; if no slot, commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
check --all-targets, clippy -D warnings, `cargo test --locked --lib` filters frozen_base_ and the diagnostics or backup tests you touched pass; the four repository gates pass. One commit per finding with pathspecs.
</acceptance>

<output>
Finish with this block and nothing after it:
## RESULT STORAGE-T3a-last
status: done | done-unverified | blocked
summary: at most 3 lines
changes: files
verification: commands with pass or fail
