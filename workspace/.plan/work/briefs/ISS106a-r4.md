# Brief ISS106a round 4 - at the trigger the delta still publishes

<task>
Same worktree and branch (task/ISS106a-a, head 784129f2; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md). Round 3's test fix works: the helper now queues a real change. The lead's lane at 784129f2: check and clippy pass; `design_later_106_a_` 4 pass, 1 fails, now on the behaviour itself: `design_later_106_a_the_slots_before_full_request_at_the_trigger_and_still_publish` panics at `src/storage/db/tests/lineage_rebase.rs:344`, "the delta published", left 505 right 506: at the trigger the replay records the rebase request but the pack count does not grow. The design (/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md, Mechanism 1) and the lead's ruling (DECISIONS 21 Nov: request at the trigger) say each replay from the trigger on asks for a rebase and still publishes into the slots left, until the lineage is full. One outcome: from 504 to 511 packs a replay with a queued change records or keeps the request and publishes its delta (pack count plus one); at 512 it refuses with `lineage_capacity_exhausted` and the old head serves. Find why the delta is not published (for example the request path returning before publication, or a compaction attempt using the slot) and fix the production code; the test stays as the design states it.
</task>

<scope>
Files as round 1: `src/collection/collector/owner_supervision.rs`, `src/storage/db/v2_lineage_rebase.rs`, `src/storage/db.rs`, `src/runtime/operator/authority.rs`, `src/collection/window/controller.rs`, `src/storage/db/tests/lineage_rebase.rs`, plus the publication function the replay calls if the cause is there (name it in your notes). If the fix needs a file outside those, stop and report `status: blocked` with file, line and evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106a-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_a_` 5 of 5; `live_delta_`, `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit` and `handback` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md: the cause and the fix. End with the RESULT block, at most 6 lines.
</output>
