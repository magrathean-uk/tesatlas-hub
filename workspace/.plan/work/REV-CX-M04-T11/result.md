## RESULT REV-CX-M04-T11
status: done
summary:
verdict: changes-required
reviewed: ce94754f
Six blocking defects and three should-fix items recorded in .plan/work/REV-CX-M04-T11/findings.md.
changes: .plan/work/REV-CX-M04-T11/findings.md, .plan/work/REV-CX-M04-T11/progress.md
verification: PASS - frozen git diff, git show/git grep inspection and report read-back. No builds or tests run.
risks: Write-path contention and inaccurate window latency figures remain.
questions_for_g: none

### Findings

- Blocking: `src/collection/collector/tick.rs:1606` - recording waits on a new mutex shared with status readers.
- Blocking: `src/collection/collector/streaming.rs:1600` - the timer starts after accepted frames wait in the local queue.
- Blocking: `src/collection/collector/streaming.rs:1640` - the end timestamp includes health reporting after commit.
- Blocking: `src/collection/collector/tick.rs:1100` - duplicate and superseded polling results increment the figures.
- Blocking: `src/collection/collector/owner_supervision.rs:75` - retries erase samples; newly opened windows can expose previous-window figures.
- Blocking: `src/collection/collector/tick.rs:304` - durable Legacy discovery observations are omitted.
- Should-fix: `src/collection/collector/tick.rs:1655` - unlabelled percentile upper bounds can misclassify the 250 ms boundary.
- Should-fix: `src/collection/collector/tests/durable_state.rs:2495` - timing assertions cannot detect misplaced production endpoints.
- Should-fix: `src/runtime/operator/tests.rs:1255` - thread-local test state prevents proving that collected samples reach operator responses.

Store-defined durability, bounded histogram memory and additive Mac status compatibility are supported by inspection.
