# Brief STREAM-PACE - stop per-frame disk syncs from stalling live collection

<task>
Hub worktree /Volumes/4TB/dev/worktrees/hub/STREAM-PACE on branch task/STREAM-PACE from main 4173bbbd. Outcome: during a drive on a busy Mac, the collector loop no longer stalls for tens of seconds on per-frame durable commits, and a stall of up to three minutes no longer ends the stream run and loses telemetry. Opus because this changes a durability setting (Tier A, storage) and the collector's loss behaviour.
</task>

<context>
Read first: /Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-STREAM-LAG/answer.md (read-only diagnosis of a real drive: 19 stalls of 5-106 s; the 106 s one filled the 40-slot channel, the producer gave up after 10 s with end_cause=QueueFull, about 87 s of telemetry lost). Code path and line numbers there are at d56471c0; main 4173bbbd has the same stream code.
</context>

<scope>
Lead decisions:
1. Timing: in `commit_stream_frame` (src/collection/collector/streaming.rs) measure the writer's accept; over 500 ms, warn with `commit_ms` and whether it was a flushed commit (no payload); add the longest commit since the last report to the existing lag warning and its recovery line.
2. Durability: the stream writer connection runs `synchronous = NORMAL` for ordinary frames and `synchronous = FULL` with `fullfsync` for the existing 5 s flushed commit (src/storage/db.rs `StreamObservationWriter`, observations_and_lifecycle.rs). The stated guarantee stays: crash-safe for every committed frame, at most 5 s of frames lost on power loss. Other connections unchanged.
3. Loss cliff: raise the stream event channel capacity (scheduler_sleep.rs / authentication.rs, 40 today) so that three minutes of frames at the highest frame rate the code allows fit; keep the producer's 10 s wait. Write down the rate and the arithmetic in your notes. The per-frame write fence and loss-fence invariants (streaming.rs about 397-420 and 1281-1290) stay exactly as they are; no batching, no spawn_blocking.
No App, protocol, window or import change.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STREAM-PACE-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report done-unverified. Tests first. Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `stream_pace_` (more than zero tests): a commit slower than 500 ms through the existing `stream_commit_hook` seam logs `commit_ms`; ordinary commits run with `PRAGMA synchronous` 1 and the flushed one with 2 plus fullfsync (the writer tests' device-flush record); committed frames survive a writer drop and reopen without a checkpoint; a consumer stall of 60 s with frames arriving at the maximum rate does not end the run (no QueueFull) and every frame is committed in order afterwards. Existing stream and collector filters pass (name them in your notes; each runs more than zero tests). check --all-targets, clippy --all-targets -D warnings and the four repository gates pass. One commit per decision, with pathspecs.
</acceptance>

<output>
Notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md. Finish with this block and nothing after it:
## RESULT STREAM-PACE
status: done | done-unverified | partial | blocked
summary: at most 5 lines
changes: files
verification: commands with pass or fail
risks: at most 3
