# Brief DIAG-STREAM-LAG - why the Hub's live stream ingestion fell behind during G's drive (read-only)

<task>
Read-only diagnosis, no code change. During G's drive on <drive-time> the installed Hub (build d56471c0) logged "Tesla stream ingestion queue is falling behind ... queue_lag_ms=5000-35000 diagnosis=local_stream_processing_lag" about a dozen times, and `window status` showed intakeLatency maxMs about 60800, p95UpperMs about 2300, overTargetCount 145 of 1065. The host was heavily loaded by other projects' builds (1-minute load 23 to 40 on 12 cores; builds run at nice 12; the Hub service at normal priority). Outcome: one answer with evidence: is the lag host starvation, or a Hub code path (for example a commit, fsync, checkpoint, lock or batch step per sample) that a loaded host exposes? If code, name the smallest fix and where.
</task>

<context>
Inputs: the Hub log `~/Library/Logs/Tesatlas Hub/hub.out.log` (read only the 2026-11-21 lines between 10:00 and 11:35 GMT that mention stream, ingestion, lag, commit, checkpoint, collector or window; never print coordinates, addresses or place names); the stream code in /Users/owner/dev/source/teslatlas-service/hub/src/collection/tesla_stream/ and what it calls to persist samples; `git -C /Users/owner/dev/source/teslatlas-service/hub` at d56471c0 (the installed build) for exact code. Do not touch the installed Hub, its data folder or its service; do not run the Hub; no cargo, no builds, no network, no keychain. If you need the intake latency target, find it in the code.
</context>

<output>
Write /Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-STREAM-LAG/answer.md: the timeline of lag warnings against what the Hub was doing at the same seconds (log evidence), the code path from a received sample to its durable commit with file:line, the verdict (host starvation, code path, or both, with confidence), and if code the smallest fix with its files and a test that would show it. Finish with this block and nothing after it:
## RESULT DIAG-STREAM-LAG
status: done | blocked
summary: at most 5 lines (the verdict first)
changes: none
