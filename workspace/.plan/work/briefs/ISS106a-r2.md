# Brief ISS106a round 2 - the early request still publishes

<task>
Same worktree and branch as round 1 (task/ISS106a-a, head 72c3db66; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md). The lead's lane compiled it (check and clippy pass) and ran the filters: `design_later_106_a_` 4 passed, 1 failed; `live_delta_` and `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit` pass. The failure: `design_later_106_a_the_slots_before_full_request_at_the_trigger_and_still_publish` panics at `src/storage/db/tests/lineage_rebase.rs:190` with "the change is queued, not published". The lead ruled the early request stays (DECISIONS 21 Nov: request at the trigger, 504 to 510 packs before a publication). One outcome: below a full lineage, a request is recorded and the delta still publishes in the same pass; find whether the code or the test is wrong and fix that one, with the reason in your notes.
The lead's `handback` run also showed 34 failures, all `UnexpectedOwner ... actual_gid: 0`: that was the lane's TMPDIR under /private/tmp (group wheel), not your code; DAY-RULES rule 17 has the fix.
</task>

<scope>
Files as round 1: `src/collection/collector/owner_supervision.rs`, `src/storage/db/v2_lineage_rebase.rs`, `src/storage/db.rs`, `src/runtime/operator/authority.rs`, `src/collection/window/controller.rs`, `src/storage/db/tests/lineage_rebase.rs`. Prefer a fix that does not touch controller.rs or authority.rs (other branches change them next). If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (read rule 17). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, TMPDIR made as rule 17 says; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106a-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_a_` all pass; `live_delta_`, `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit` and `handback` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md: the cause and the fix. End with the RESULT block, at most 6 lines.
</output>
