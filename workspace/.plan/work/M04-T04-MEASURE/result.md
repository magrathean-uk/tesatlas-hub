## RESULT M04-T04-MEASURE
status: done
summary: Script and guide written; 60-second live test completed. Measures service CPU and phys_footprint today. Read p95 requires a paired credential; intake p95 requires instrumentation.
changes: .plan/work/M04-T04/measure.sh, .plan/work/M04-T04/measure.md, .plan/work/M04-T04-MEASURE/progress.md
verification: PASS bash -n; PASS live run exit 0; PASS sample schema, duration and private permissions.
risks: One-hour idle acceptance remains unproven; service-only memory excludes helpers; intake and installed read p95 remain unmeasured.
questions_for_g: none
### Findings
Printed summary:
Start UTC: 2026-11-16T20:05:54Z
End UTC: 2026-11-16T20:06:55Z
Hub source commit: f0d170345d397103c3458a997568b40d1fcf9163
Samples: 7; CPU intervals: 6
CPU average (% one core): 0.350
CPU maximum interval (% one core): 1.401
Footprint median (MiB): 5.751
Footprint maximum sampled (MiB): 7.423
Footprint lifetime peak (MiB): 7.423
Window phases seen: closed, open, pending
Maximum observed descendants (excluded): 0
Scope: service process only; S2b process-group compliance not established.
Intake p95: not measured: no admitted-observation-to-durable-commit metric exposed
Read API p95: not measured: installed TLS read API requires a paired-device credential; no Keychain access permitted
Idle verdict: not established; requires one hour independently confirmed idle.
Run: complete
Source anchors and the smallest proposed intake instrumentation change are documented in .plan/work/M04-T04/measure.md.
