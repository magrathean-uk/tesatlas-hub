# Brief REV-CX-M04-T11 - the one review of the intake latency figure at ce94754f

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `ce94754f` (branch `task/M04-T11-intake-latency`). Review `git diff 1ac8196a..ce94754f` (one commit, six files: `src/collection/collector/tick.rs`, `owner_supervision.rs`, `streaming.rs`, `src/runtime/operator/authority.rs`, and two test files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for: the collection targets include "at most 250 ms p95 from an admitted observation to durable commit on the named host and storage, excluding upstream delivery time", and the Hub exposed no such figure. This change keeps the figure in memory for the current collection window and reports it in the operator's `window status` answer as `intakeLatency` (epoch, count, p50Ms, p95Ms, maxMs). Acceptance: the block M04-T11 in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`. The writer's notes on the two points it measures between: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/notes.md`; its result: `result.md` beside it. Claims to be checked, not trusted. A Claude model (Sonnet) wrote it.
- Reported executing results: 6 `intake_latency` tests, 699 collector and operator tests, Clippy with -D warnings and the layout gate pass.

## Task
1. Are the two points right for the target's words: does the start mark the moment an observation is admitted (not when it was requested from Tesla, and not after the commit began), and does the end mark a commit that is durable as the store defines it (not merely a returned call into a write queue)? Is upstream delivery time excluded?
2. Cost and safety on the write path: nothing but clock reads and a bounded in-memory record is added; no lock is held longer or taken in a new order; no durable write, no file, nothing on an empty poll; the record cannot grow without bound over a four-hour window, and what it does when the bound is reached is sound for a p95.
3. Correctness of the figures: the p50, p95 and maximum over the samples kept; duplicates, refused results and failed commits are not counted; the reset when a window's run starts and on restart cannot mix two windows.
4. Exposure: the operator answer gains only these numbers; no identifier, token or payload; the answer's existing consumers (the Mac app reads `window status`) are not broken by the new key.
5. The tests can fail for the faults they are named for.

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line and the concrete sequence. Blocking means: collected data can be lost, delayed or corrupted by the measurement; a lock or wait is added to the write path; or the figure reported is not the figure the target names. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: ce94754f`.
