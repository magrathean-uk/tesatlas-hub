# Brief REV2-CX-M04-T11 - yes or no on the repaired intake latency figure at 95d63230

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `95d63230` (branch `task/M04-T11-intake-latency`). This round covers the repair: `git diff ce94754f..95d63230` (two commits, eight files), read against the whole change `git diff 1ac8196a..95d63230` where you need it. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of ce94754f: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/findings.md` (B1 to B6, S1 to S3). What the repair was told: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/repair.md`. The rule that decides the design: measuring must never make collecting wait; a sample that cannot be recorded at once is dropped and counted as dropped. The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/result.md`. Claims to be checked, not trusted. An Opus writer made the repair.
- Reported executing results at 95d63230: 7 `intake_latency` tests; 699 collector and operator tests with one timing test that timed out on a loaded host and passed alone; Clippy with -D warnings; the repository gates.

## Task
1. For each of B1 to B6 and S1 to S3: fixed or not at 95d63230, with path:line.
2. Look hardest at: whether anything on either collection path can still wait for a reader, a logger or another collector because of the measurement (locks, channels, allocation under a lock, tracing); where the live connection's start time is taken and that it travels with the frame to the commit; that the end is taken immediately after the durable commit returns; that only observations this transaction inserted are counted, including the discovery reads; that the record is tied to the window's own identity, starts when the window opens, survives a collector retry, and can never be shown beside another window; what happens to samples at the dropped-sample path and that the count is reported.
3. The risk the writer names (an open refused at the same moment a retry starts loses that retry's samples): is that the only case, and is it harmless as described?
4. Name a new defect only where the repair itself introduces one.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T11/findings.md`.

Blocking means: collected data can be lost, delayed or corrupted by the measurement; a lock or wait is added to the write path; or the figure reported is not the figure the target names. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 95d63230`.
