# Brief INTAKE-LAG - why the Hub's intake falls behind in window 22

<task>
Read-only diagnosis. The Hub installed on this Mac (build 6e81ab76, hub main) is collecting in window 22 (<charge-details>). `tesatlas-hub --config "$HOME/Library/Application Support/Tesatlas Hub/config.toml" window status` reports intake latency for this window: p95 about 1.5 s against a 250 ms target, 10% of observations over target, and a maximum of 2,253 s. `~/Library/Logs/Tesatlas Hub/hub.out.log` shows "Tesla stream ingestion queue is falling behind ... queue_lag_ms=5000-13600 diagnosis=local_stream_processing_lag" every few minutes, and the live stream resumed only at <time> (a 53-minute source gap after the <time> open). The Mac is heavily loaded (load about 30 to 40, other projects' processes plus build slots; swap about 8 GB). One outcome: a short, evidenced explanation of (1) where the time goes between admission and durable commit (code path with file and line), (2) what the 2,253 s maximum was, (3) why the stream started 37 minutes after the window opened, and (4) whether any of it loses data or only delays it; then the smallest fixes worth making, each as one-outcome task text.
</task>

<rules>
Read the hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show main:<path>` and `git grep` (never check out or build). Read the Hub's logs and run only the read-only `window status` above; never stop, start or signal the service, never open its database for writing (read-only `sqlite3 "file:...?mode=ro"` is allowed), no Keychain call, no network call. Never print tokens or positions. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md. End with the RESULT block, at most 8 lines: the four answers in one line each and the fixes proposed.
</output>
