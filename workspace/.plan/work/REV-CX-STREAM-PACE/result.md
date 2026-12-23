## RESULT REV-CX-STREAM-PACE
status: done
summary: Changes required. Reviewed Hub `4173bbbd..01c4e0d2` in one read-only pass. Recorded five P2 and two P3 findings.
changes: `.plan/work/REV-CX-STREAM-PACE/findings.md`, `.plan/work/REV-CX-STREAM-PACE/progress.md`
verification: Frozen `git show`, `git diff` and `git grep` inspection complete. `git diff --check 4173bbbd..01c4e0d2` and report line-anchor validation passed.
risks: Power-cut and shutdown cases were assessed by source inspection.
questions_for_g: none

### Findings

- **P2** `src/storage/db.rs:663` — A delayed NORMAL commit can complete past the flush interval. Catch-up can also commit more than five seconds of sampled telemetry between flushes.
- **P2** `src/storage/db/observations_and_lifecycle.rs:691` — A drive-closing frame or final drained frame can remain unsynced when the window records its hand-back.
- **P2** `src/collection/window/controller.rs:1119` — Restart can claim coverage over a lost WAL tail, causing import to skip source positions in the missing interval.
- **P2** `src/collection/collector/authentication.rs:175` — The producer accepts five samples per second, which can cause `QueueFull` after about 164 seconds of a 180-second stall.
- **P2** `src/collection/collector/streaming.rs:645` — A full queue takes 57.6 seconds to drain at 75 ms per frame, exceeding the 50-second service shutdown budget.
- **P3** `src/collection/collector/streaming.rs:1650` — The synchronous log write can stall the collector and inflate its intake latency measurement.
- **P3** `src/storage/db.rs:666` — A slow duplicate or failed transaction can log `flushed=true` without syncing the WAL.
