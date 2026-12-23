## RESULT REV-CL-M04-T12
status: done
summary: verdict: changes-required
reviewed: effaad3b
One blocking defect. When Tesla says "try again later" (Busy: 429/503 or Close 1013), the Hub now retries every 15 to 30 s indefinitely instead of every 150 to 300 s. The class seen in the original incident (protocol_violation) keeps its old timing, and no code notices a second listener.
Full findings are in .plan/work/REV-CL-M04-T12/findings.md (in the teslatlas-service workspace).
changes: .plan/work/REV-CL-M04-T12/findings.md, hub/.plan/work/REV-CL-M04-T12/progress.md
verification: none (read-only review; read with git show, git diff and git grep only)
risks: Live-car behaviour is not shown by a review: how the 301 s session ends on the wire, what a second listener produces, and whether the car still goes to sleep at the faster reconnect cadence. The whole collector suite has not run at effaad3b.
questions_for_g: none
### Findings
- B1 src/collection/tesla_stream/policy.rs:187, :53. Busy now uses the 30 s cap. Busy comes from upgrade 429/503 (:305), hello 429/503 (:284) and Close 1013 (session.rs:835). Hello and 1013 never carry Retry-After. Sequence: Tesla answers every attempt with 1013; after four quick retries the Hub waits 15-30 s each time, so 120-240 token-bearing subscribes an hour (12-24 before). The new test (recovery_tests.rs:1631) and sc49 (tests.rs:929) lock this in. Fix: give Busy its own cap at the old 300 s.
- S1 policy.rs:190, session.rs:1959. Protocol keeps its 2 s to 300 s schedule. If a second listener shows up as rejected frames, the 614 s recovery repeats exactly. Nothing notices a second listener, and no test measures Protocol recovery timing.
- S2 policy.rs:53/:66. The 30 s caps have no time limit: 120-240 attempts an hour for an outage that lasts hours. Each Vehicle end also asks for an immediate Owner API state check with no spacing (collector/streaming.rs:1129, collector/scheduler.rs:2130), so 15-30 s checks while the car is online.
- S3 policy.rs:160, collector/streaming.rs:1128. If the 301 s end arrives as vehicle_disconnected, the Hub waits 7.5-15 s, and every 5 minutes it logs an outage, makes a state check and brings a fallback read forward. Only a socket end after a stable session reconnects in 1-2 s. The join neither loses nor doubles stored rows (session.rs:728 plus the storage watermark).
- S4 session.rs:869, :872, :2109, :1708, :1959. An unknown error_type is labelled "server_error", not "unknown". The grammar-checked token and the per-session counts stay at DEBUG. After three mixed rejections only the third reason is kept.
- N1 Checked and correct: each attempt asks the egress gate (session.rs:1304) and the gap between attempts ends with the window (:259-279). No stream is started for an asleep or offline car (collector/scheduler_sleep.rs:683, :723). A Vehicle end now starts the driving fallback at once. No stuck state found. Labels are fixed text and leak nothing.
- N2 Tests: the eight m04_t12 tests would fail against the old code for their named faults. The "recover within thirty seconds" test measures only the local wait, not recovery. No test covers Protocol timing or the rate of state checks.
- N3 Live-only checks: whether the car still goes to sleep at the 15-30 s Vehicle cadence; what wire message ends the 301 s session; what a second listener sends. That last one needs S4 to be visible.
