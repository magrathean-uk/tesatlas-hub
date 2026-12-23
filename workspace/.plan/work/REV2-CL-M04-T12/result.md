## RESULT REV2-CL-M04-T12
status: done
summary: verdict: changes-required
reviewed: 9dcc7052
B1, S3 and S4 are fixed. S1 and S2 are fixed only when the refused sessions deliver no data. One new blocking defect (B2): any session that gets a single accepted frame (a duplicate counts) resets the outage, so the five-minute fast phase can restart again and again. Full findings: .plan/work/REV2-CL-M04-T12/findings.md (in the workspace, beside hub/).
changes: .plan/work/REV2-CL-M04-T12/findings.md (workspace), hub/.plan/work/REV2-CL-M04-T12/progress.md
verification: none (read-only review; read with git show/diff/grep only; no builds, tests or network)
risks: B2 lets one car make about 300-700 stream connects an hour during a two-listener fight; no test covers sessions that deliver one sample and are then refused; live wire forms are still unproven (needs a drive)
questions_for_g: none
### Findings
- B1 fixed: Busy waits 150-300 s and honours Retry-After (src/collection/tesla_stream/policy.rs:196, :225-227). It never touches the outage clock (:140). The quiet path keeps Busy slow (src/collection/tesla_stream/session.rs:1048-1053).
- S1 fixed only for refused sessions that deliver no data: Protocol now follows the shared fast-then-slow rule (policy.rs:185-194). The incident-replay test is recovery_tests.rs:2010-2106. It does not hold for the case it was made for (B2).
- S2 fixed only for refused sessions that deliver no data: at most five fast minutes, then 150-300 s (policy.rs:139-144, :189-193). In that case: about 24 attempts in the fast phase, then 12-24 an hour. Targeted state check at most once a minute per car, never for an asleep or offline car (src/collection/collector/streaming.rs:1077-1092, src/collection/collector/scheduler.rs:2148-2189).
- S3 fixed: a session that delivered data for over 60 s reconnects in 1-2 s with no event, so no outage, no check and no early fallback (session.rs:1633-1635, :1054, :1082). If that reconnect fails, the ordinary outage starts at the failure and the Driving fallback read is due one interval after the last read (scheduler.rs:2243-2253).
- S4 fixed: unknown types are labelled `unrecognised_error` (session.rs:874-882, :919). The grammar-limited token goes into the INFO record (:886-903, :1066). The INFO summary on a Protocol end keeps a count per reason (:1768-1794, :2037).
- B2 blocking, introduced by the repair: on_first_accepted now resets everything (policy.rs:163-165), and it runs on every session's first accepted frame (session.rs:2101-2105). Before, only 60 s of a working session reset Transport back-off. Pattern: one sample, then the session is refused within seconds. Each such end starts a new outage at 1-2 s. That is about 300-700 TLS connects and subscribes an hour per car, for as long as the window is open. effaad3b gave 120-240 an hour; the original code settled at 12-24.
- B2 fix: end the outage only on the 60 s stable timer (on_stable), keep the outage clock through shorter sessions, and do not let a duplicate alone reset it. Add a stub test of sessions that each give one sample and then end.
- Changed older tests: the Busy, shared-clock and quiet-reconnect changes each follow rulings 1, 2, 4 or 5. sc68, sc53, sc59/sc60, sc82 and the 60 s r37 test follow the writer's reading of ruling 2 that one accepted frame counts as delivered data; that reading is B2. sc87 was loosened to "15 s or less, or 150 s", which ruling 2's phase boundary explains. No test was loosened only to make the repair pass.
- N1: the stream-check pending flag is never cleared after a check is answered. The 60 s limit then also delays the scheduler's own 408 check by up to 60 s, and an asleep or offline car can have that check cancelled. Neither wakes a car.
- N2: a Busy end of a stable session emits no event for 150 s up to 3,600 s. Only the 30 s Driving frame-silence rule notices it.
- N3: the INFO error_type blocks only a token equal to the vehicle tag; a token that contains it would reach INFO.
- N4: the stored unknown token is cosmetic only (every frame that sets it ends the session). The default echo guard before subscribe is acceptable.
- N5: the "no stream_outage" log check in the stable-reconnect test can never fail; the event assertions above it carry the test.
