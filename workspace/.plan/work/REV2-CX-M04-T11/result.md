## RESULT REV2-CX-M04-T11
status: done
summary:
  verdict: changes-required
  reviewed: 95d63230
  No. B1, B5 and S1 remain open; S2 remains a coverage note.
changes: .plan/work/REV2-CX-M04-T11/findings.md, .plan/work/REV2-CX-M04-T11/progress.md
verification: PASS - frozen git show/diff/grep inspection and git diff --check; no builds or tests, as instructed.
risks: Measurement can delay collection; refused-open races hide samples without counting drops; the exact verdict can falsely pass within one microsecond above 250 ms.
questions_for_g: none
### Findings

| Item | Fixed? | Source anchor |
| --- | --- | --- |
| B1 | No | hub/src/collection/collector/tick.rs:1818 |
| B2 | Yes | hub/src/collection/collector/streaming.rs:1482 |
| B3 | Yes | hub/src/collection/collector/streaming.rs:1645 |
| B4 | Yes | hub/src/collection/collector/tick.rs:342 |
| B5 | No | hub/src/collection/collector/tick.rs:1847 |
| B6 | Yes | hub/src/collection/collector/tick.rs:484 |
| S1 | No | hub/src/collection/collector/tick.rs:1706 |
| S2 | No | hub/src/collection/collector/tests/durable_state.rs:2761 |
| S3 | Yes | hub/src/runtime/operator/tests.rs:1297 |

The writer’s risk is neither the only case nor harmless: two concurrent refused opens can hide the window’s accumulated and future samples without any collector retry.

Full reasoning and evidence: .plan/work/REV2-CX-M04-T11/findings.md
