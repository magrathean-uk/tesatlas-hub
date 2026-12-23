# Brief REV-CX-STREAM-PACE - Tier A review of the stream commit durability and queue change

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STREAM-PACE frozen at 01c4e0d2, base main 4173bbbd (commits 0c6658de durability, 2020e731 timing, 01c4e0d2 capacity). Brief with the lead's decisions: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/STREAM-PACE.md. Why: /Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-STREAM-LAG/answer.md. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md.
Read with git show, git diff 4173bbbd..01c4e0d2, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Durability: the stream writer's connection now commits ordinary frames at `synchronous = NORMAL` (WAL) and the existing 5 s flushed commit at `FULL` with `fullfsync`. Is the stated guarantee still true: every committed frame survives a process crash, and a power cut loses at most the frames since the last flushed commit? Can the pragma leak to another connection or stay at NORMAL for a commit that must be durable (the last frame of a run, a lifecycle change such as a drive or charge closing, the watermark, a window closing and its hand-back, a checkpoint)? Does any other code assume a stream frame is on disk once committed (hand-back coverage, acknowledgements to the car or to Tesla, the write fence and loss fence in src/collection/collector/streaming.rs)?
2. After a power cut that loses the last unflushed frames: does the Hub reopen to a consistent state (WAL intact, no torn lifecycle state, watermarks not ahead of data), and is the loss recorded as a gap rather than silently bridged?
3. Queue: the stream event channel grows from 40 to 768. Memory bound per vehicle, and does any timeout, backpressure or loss accounting assume the old size (the producer's 10 s wait, the drain batch of 16, shutdown draining within the shutdown budget)?
4. Timing code: no payload or location in the new log fields; the measurement does not add blocking work to the collector loop.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/findings.md with verdict approve or changes required.
