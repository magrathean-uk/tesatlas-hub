# Brief ISS106a round 3 - the early-request test queues a real change every time

<task>
Same worktree and branch (task/ISS106a-a, head 6c68984c; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md). The lead's lane at 6c68984c: check and clippy pass; `live_delta_` 5, `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit` 1 and `handback` 58 pass; `design_later_106_a_` 4 pass and 1 fails: `design_later_106_a_the_slots_before_full_request_at_the_trigger_and_still_publish` still panics inside `rebase_test_queue_mutation` (`src/storage/db/tests/lineage_rebase.rs:190`, "the change is queued, not published"), so one of its calls queues no mutation. Note `src/storage/db/maintenance.rs:158-160`: once `suspend_min_resolved` is set, an upsert keeps the stored `suspend_min`, so alternating 7 and 8 may not be a change at all. One outcome: the helper makes a change the store really writes on every call (find out which call failed first, by putting the call's position in the assertion message), and the test passes; no production file changes.
</task>

<scope>
Files: `src/storage/db/tests/lineage_rebase.rs` only, and in it only the helper `rebase_test_queue_mutation` and the failing test (another branch, ISS106b, adds tests to this file). If a production change turns out to be needed, stop and report `status: blocked` with file, line and the evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106a-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_a_` all pass (5 of 5); `cargo check --locked --all-targets` and clippy `--all-targets -- -D warnings` pass; the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md. End with the RESULT block, at most 5 lines.
</output>
