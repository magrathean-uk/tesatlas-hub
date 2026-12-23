# Brief STREAM-PACE round 2 - keep the timing and the bigger queue, defer the durability change

<task>
Same worktree and branch (task/STREAM-PACE at 01c4e0d2). The review (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/findings.md) showed that committing stream frames at `synchronous = NORMAL` needs more than this task can carry (forced flushes at lifecycle changes and stop, restart-gap accounting for a lost tail). Lead decision: take the durability change out again and land the two parts that stop the telemetry loss and name the cause next time. Outcome: stream commits are exactly as durable as on main; slow commits are logged with their time; a long consumer stall no longer ends the stream run; orderly shutdown stays inside its budget with a full queue. Opus because the stop path and the loss accounting are touched.
</task>

<instructions>
Lead rulings:
1. `git revert 0c6658de` (a revert commit; never rebase). Drop or adapt the tests that asserted NORMAL; keep any test of yours that still holds on main's behaviour. Findings 1, 2 and 3 are closed by the revert; say so in the notes, with one line that the durability change waits for `commit_ms` data from real drives.
2. Finding 4: state the queue bound in frames. Capacity 2048 for the stream event channel; in the notes give it as frames and as time at the rate observed on 21 Nov 2026 (about 3 frames a second, so about eleven minutes), with no claim about a maximum rate. The producer's 10 s wait stays. Test: a stalled consumer with 2000 frames queued does not end the run, and every frame is committed in order when it resumes.
3. Finding 5: a full queue must not exhaust shutdown. The orderly-stop drain and the producer-end drain stop writing when the collector's stop allowance is nearly used (keep a margin you can justify from the existing budget constants in src/runtime/shutdown.rs and the collector's allowance); the frames not written are recorded through the existing loss accounting as a gap that starts at the first unwritten frame, never silently dropped and never written after the loss fence. The producer-end path drains in the normal 16-event batches so the loop keeps serving its other work. Test with 2048 queued frames and a 75 ms commit hook: stop returns inside the allowance, the gap is recorded, nothing is written after the fence.
4. Finding 6: sample the intake timestamp before any warning is emitted, and limit the slow-commit warning to one per 5 s per vehicle (the next one carries the count it suppressed).
5. Finding 7: `flushed` is reported from what the commit did: true only when a write committed in flush mode; a duplicate, a no-write or a failed write reports false.
The write fence and loss fence invariants stay as they are; no batching, no spawn_blocking. No App, protocol, window or import change.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STREAM-PACE-r2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`. Run `cargo check --locked --all-targets` in a lane entry as soon as the code is written, before the tests, so a compile error is found in your session; no slot: commit and report `status: done-unverified` with the commands not run. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters stream_pace_, stream_device_flush, intake_latency, production_stream_queue_backpressures, a_backlogged_stream_gives, sc62_a_full_queue, tesla_stream::read_loop_tests, and the collector stop and shutdown filters you touched (name them; each more than zero tests). Four repository gates pass. One commit per ruling with pathspecs. Append a table (finding, fix, test) to /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md.
</acceptance>

<output>
End with the RESULT block.
</output>
