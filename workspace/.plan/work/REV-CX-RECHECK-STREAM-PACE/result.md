## RESULT REV-CX-RECHECK-STREAM-PACE
status: done
summary: Verdict **changes required** on `1ce6813e`. Six of seven findings closed. Stream commits match main `4173bbbd` for durability. The orderly-stop and finished-tail finding remains open.
changes: `.plan/work/REV-CX-RECHECK-STREAM-PACE/findings.md`, `.plan/work/REV-CX-RECHECK-STREAM-PACE/progress.md`
verification: `git show`, `git diff` and `git grep` inspection completed. `git diff --check` passed for the repair and main comparison. No build or runtime tests run.
risks: Three P2 defects involving gap persistence, queued telemetry and authentication evidence.
questions_for_g: none

### Findings

1. **CLOSED** - The revert restores `synchronous = FULL` for stream commits. `src/storage/db/catalogue_helpers.rs:585`, `src/storage/db.rs:646`.
2. **CLOSED** - Drive closes and final drained frames use main’s lifecycle transaction and durability settings. `src/storage/db/observations_and_lifecycle.rs:621`, `src/collection/collector/streaming.rs:418`.
3. **CLOSED** - The revert removes the NORMAL WAL-tail loss scenario. Restart coverage matches main. `src/collection/window/controller.rs:1070`, `src/storage/db/catalogue_helpers.rs:585`.
4. **CLOSED** - The channel holds 2048 events. The eleven-minute figure reflects the observed rate, and the producer retains its ten-second wait. `src/collection/collector/authentication.rs:187`, `src/collection/tesla_stream/session.rs:1218`.
5. **OPEN** - The drain checks the loss fence before each new write. With admission intact and a successful gap commit, the gap covers the first unwritten frame. The 20-second cutoff only bounds the start of frame writes, and queued frames can still be lost between batches. `src/collection/collector/streaming.rs:410`, `src/collection/collector/streaming.rs:465`, `src/collection/collector/owner_supervision.rs:1215`.
6. **CLOSED** - Intake timing ends before the warning. Each vehicle gets at most one slow-commit warning per five seconds, with the suppressed count on the next warning. `src/collection/collector/streaming.rs:1688`, `src/collection/collector/streaming.rs:1718`.
7. **CLOSED** - The writer clears `flushed` for each attempt and sets it only after a successful flush-mode frame commit. `src/storage/db.rs:653`, `src/storage/db.rs:680`.

**New P2 defects**

- **The stop consumes queued frames before persisting their gap.** A SQLite lock timeout can leave the gap starting at shutdown rather than at the first unwritten frame. Separate gap transactions per stream can also exhaust the shutdown allowance. `src/collection/collector/streaming.rs:453`, `src/collection/collector/streaming.rs:695`, `src/storage/db/collector_state.rs:1210`.
- **A settings change between batches can discard a finished run’s remaining frames.** The queue preserves order and consumes each frame once while the runtime stays active. If the car is disabled or removed between batches, the settings stop consumes the rest without storing them or recording a gap. `src/collection/collector/owner_supervision.rs:358`, `src/collection/collector/streaming.rs:1359`, `src/collection/collector/scheduler.rs:2343`.
- **The completion check can skip a final control event.** The producer can enqueue an event and finish between the empty-queue and completion checks. The fallback drain still attempts to store eligible telemetry, but it discards control events such as `AuthRejected`. `src/collection/collector/streaming.rs:1402`, `src/collection/collector/streaming.rs:410`, `src/collection/collector/owner_supervision.rs:386`.
