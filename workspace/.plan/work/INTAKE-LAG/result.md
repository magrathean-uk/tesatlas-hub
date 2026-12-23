## RESULT INTAKE-LAG
status: done
summary: (1) Poll ticks wait, with no time limit, for the publication gate at src/collection/collector/tick.rs:1083. Stream frames wait in the 40-slot queue (src/collection/collector/streaming.rs:1549) while the same loop runs the tick (tick.rs:1358) with no stream draining. On a loaded host that gives p95 1.5 s and 15 queue-lag warnings of 5.2-13.6 s.
(2) The 2,253 s maximum is the first-contact snapshot. It was admitted at <time> and blocked on the gate until <time>, when the start-up handback publication released it (src/runtime/operator/authority.rs:669-771). That publication ran 19:56:24 to <time> and included converting the legacy kept stage to a kept archive. Earlier runs took 32 and 34 minutes, so this recurs.
(3) The stream starts from reconcile_streams (src/collection/collector/owner_supervision.rs:397) only after that blocked tick returned. The "upstream_stream_gap" log label is wrong here: the gap was local.
(4) Admitted data was delayed, not lost: no queue-full stream ends in the whole log. About 37.5 minutes of charging (<time> to <time>) was never collected.
changes: .plan/work/INTAKE-LAG/diagnosis.md, .plan/work/INTAKE-LAG/progress.md
verification: tesatlas-hub window status (read-only) pass; log and code evidence matched (<time> - <time> = 2,253.06 s, the reported maximum)
risks: the handback for window seq 20 reported gaps [] over a 34-minute collector stall, so this window's 37-minute hole may also go unrecorded (it closes at 00:11 and I did not verify this); every window opening within about 15 minutes of a handback publication will stall the same way until F1 or F2 lands; how the 32-52 minutes divide between publication phases is not measured
questions_for_g: none
### Findings
F1: a poll tick's durable commit no longer waits for the publication gate; only the compatibility publication after it does, and it moves to a later tick when the gate is busy.
F2: the handback publication holds the gate only for its final swap and publish; decoding, conversion and planning run without it.
F3: stream queues keep draining while commit_tick waits and publishes (wrap it in StreamPump::while_waiting).
F4: the stream health report tells a local start delay apart from an upstream gap (the gap baseline resets when each stream run starts).
F5: a handback records a gap for any stretch over T_gap in the open window where a local block meant nothing was committed.
F6: the handback publication logs how long each phase takes.
