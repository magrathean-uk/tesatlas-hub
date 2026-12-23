# Brief LISTENER-WEDGE - why the Hub's TLS listener stopped answering

<task>
Read-only diagnosis. On G's Mac the installed Hub (build 6e81ab76, running since the 19:56 GMT install on 21 Nov, pid 25630) keeps collecting in window 23, but since some time between 00:12 and 02:30 GMT on 22 Nov its listener on `0.0.0.0:8443` accepts TCP and never completes the TLS handshake: `serving-check` gets no answer for 120 s ("the Hub service is not serving its configuration on its listener", `src/application/main/pairing.rs:1192`), `openssl s_client` hangs, and connections pile up in CLOSE_WAIT. A 3-second `sample` of the process is at `/Volumes/4TB/dev/jobs/teslatlas-service/listener-wedge-20261122/sample.txt` (29 threads: 12+ tokio workers, hub-window-supervisor, hub-operator-channel and others). The control channel still works (`window status` answers). One outcome: an evidenced explanation of what the listener's accept or TLS task is waiting on (from the sample's stacks and the code path: file and line), whether it can recur after a restart, and the smallest fix as one-outcome task text.
</task>

<rules>
Read the hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show 6e81ab76:<path>` and `git grep` (never check out or build). Read the sample file and `~/Library/Logs/Tesatlas Hub/hub.out.log` (timings only; never print tokens or positions). Do not stop, start, signal or sample the service yourself; no Keychain call, no network call. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/diagnosis.md. End with the RESULT block, at most 6 lines: the cause, recurrence, and the fix.
</output>
