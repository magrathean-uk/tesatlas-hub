# Brief ISS98-109 last fix - four residual items, no further review

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/ISS98-109, branch task/ISS98-109 at 2d14fd51. Close exactly these items from /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS98-109/findings.md, each with a test in design_later_98_ or design_later_109_, as ruled:
1. New P2 (lease cuts a still-current prepared pack): the pack route consults the current prepared catalogue first and uses the lease path only for an object that is not current, so a current object streams with the bearer check alone as before.
2. Open finding 4: the `PhysicalV3SecondHeadUnsupported` arm (blocked successor seen on the second read) consults the live lease before answering 503, like the public-swap fallback.
3. Open finding 6: the reservation's byte sum counts every lease row still in the reference set, including expired rows inside their one-hour grace, so a clock step back cannot let old and new rows exceed a cap together.
4. Open finding 7: an expiry observed on a fetch marks the lease row expired (a tombstone kept until the normal grace and reclaim) instead of deleting it, so the encrypted backup still classifies the file as expired lease-only and skips it; the tombstone must still stop the lease reviving after a clock rollback or restart (finding 8 stays closed).
Nothing else changes. Your earlier notes: /Users/owner/dev/source/teslatlas-service/.plan/work/ISS98-109/notes.md.
</task>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/ISS98-109-last-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report done-unverified. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters design_later_98_, design_later_109_, pack_offers, hub_sync, prepared_map, catalogue_maintenance, data_recovery::tests::encrypted. Four repository gates pass. One commit per item with pathspecs.
</acceptance>

<output>
Append the four items (fix, test) to the notes. Finish with this block and nothing after it:
## RESULT ISS98-109-last
status: done | done-unverified | blocked
summary: at most 4 lines
changes: files
verification: commands with pass or fail
