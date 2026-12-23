# Brief STREAM-PACE last fix - three stop and drain edges at the review cap

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/STREAM-PACE, branch task/STREAM-PACE-sp at 1ce6813e. Both review rounds are spent. The last re-check (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-STREAM-PACE/findings.md, "New findings" 1 to 3) closes six of seven earlier findings and finds three P2 edges in the new stop and drain code. Lead ruling: one bounded fix for exactly these three, each proved by a test that fails on 1ce6813e and passes after; there is no further review, so keep each change small and local. Outcome: no queued frame or control event is lost or falsely covered on these three paths.
</task>

<instructions>
1. Finished producer, last control event (finding 3): sample the producer's completion before the emptiness of its queue (main's order), so an event queued before the producer exits always reaches the normal event handler. Test: a producer that queues `AuthRejected` and exits in the window between the two checks; the credential path sees it.
2. Settings stop with a finished tail (finding 2): before a settings change disables or removes a car whose stream producer has finished, drain that stream's queued tail through the normal path while the car is still eligible (as main did in one call), or record a gap from the first unwritten frame; pick the smaller change. Test: enabled car, finished producer, tail larger than one drain batch, car disabled between batches; every queued frame is committed once and in order, or a gap covers exactly the unwritten ones.
3. Orderly stop gap (finding 1): coverage must never claim the time of a dropped frame. Commit the gap before the tail is discarded, or keep the stop record at the last durable frame when the gap cannot be written; log "gap recorded" only after its commit; a failed gap write reaches the lease-release decision as a failure, not as the earlier `Recorded`. Write the stop gaps of all streams in one transaction and only while the stop allowance remains (check the remaining time first, measured from the stop signal the supervisor passes). Test: the gap transaction fails (lock held past the busy timeout) and coverage still ends at the last durable frame; three streams with full tails stay inside the allowance.
Do not change the 2048-frame channel, the 20 s frame allowance, the commit-timing logs, the flushed flag or synchronous FULL. Do not touch other modules. If a fix needs a change outside streaming.rs, owner_supervision.rs, tick.rs, scheduler.rs, collector_state.rs and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/spl$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/SP-last-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: clippy --all-targets -D warnings, `cargo test --locked --lib` filters stream_pace_, collection::collector, tesla_stream::read_loop_tests and a_backlogged_stream_gives (each more than zero tests, all pass). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md naming the three tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>
