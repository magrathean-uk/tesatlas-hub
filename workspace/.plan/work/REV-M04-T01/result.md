## RESULT REV-M04-T01
status: partial
summary: verdict: changes-required
  reviewed: 8e15c1c
  Source review complete; six blocking findings.
  Cannot save findings.md to the requested directory because the sandbox permits reads only. Findings follow.
changes: none
verification: PASS - frozen HEAD and main base confirmed; git diff main...8e15c1c and supporting call paths inspected; git diff --check passed. No builds, tests or git writes.
risks: Source analysis only; scenarios were not executed.
questions_for_g: none
### Findings
Paths below are relative to /Volumes/4TB/dev/worktrees/hub/M04-T01.

1. **Blocking - cadence-error startup bypasses the gate.** `src/collection/collector/terrain.rs:155`: the new check occurs downstream of the cadence-violation return at line 75. With valid admission and vehicle lineage but invalid cadence, an entry with a closed window reaches `run_cadence_configuration_wait`, acquires the lease (line 250), writes the wait state and creates the cursor key without asking the egress gate. Required fix: check the gate before branching into any startup path, including configuration wait.

2. **Blocking - the startup check does not fence later writes at expiry.** `src/collection/collector/owner_supervision.rs:100`: the permit is immediately dropped. Subsequent write checks validate admission only (`tick.rs:1526`); the heartbeat also renews without checking the window (`owner_supervision.rs:1675`). If the host resumes beyond expiry before the window supervisor runs, a ready heartbeat or tick can write despite the expired window. Required fix: retain window authority throughout the run, recheck it before each mutation and stop background work when it ends, preserving only explicitly authorised shutdown operations.

3. **Blocking - first or changed inventory still commits outside the tick.** `src/collection/collector/owner_supervision.rs:73`: the first list after every restart calls inventory acceptance, which separately commits source registration and inventory reconciliation (`authentication.rs:49`, `:65`). The tick then commits separately. A renamed car also reaches independent registration transactions through `tick.rs:124`. Required fix: perform inventory and identity mutations inside the tick transaction; the memory cache alone cannot enforce one transaction per tick.

4. **Blocking - slow requests still split one tick into multiple commits.** `src/collection/collector/tick.rs:1218` and `:1223`: when one vehicle answers and another remains pending beyond `K_TICK_COMMIT_AGE`, the first batch commits, then the later result commits again within the same tick. Required fix: reconcile the commit-age mechanism with M04-T01's one-transaction requirement and commit each tick once.

5. **Blocking - plain retry lifts Owner API refusal without the required change.** `src/collection/collector/scheduler_holds.rs:152`: the revised text recommends retry, but `owner_supervision.rs:489` invokes credential retry and line 492 applies the owner action. `scheduler_holds.rs:1122` restores Collecting; credential `owner_retry` also clears API refusal (`src/auth/credentials.rs:1710`). Thus retrying unchanged credentials and configuration sends another list. Required fix: preserve Owner API refusal through ordinary retry and require fresh sign-in or a configuration change.

6. **Blocking - the restart test permits an unchanged poll to write.** `src/collection/collector/tests/collector_resilience.rs:591`: after restarting an unheld asleep car, the first unchanged list can rewrite its scheduler phase timestamp and counters. The test allows this instead of asserting no durable write. Restoration retains phase time only for selected holds or suspension (`scheduler_state.rs:713`). Required fix: preserve unchanged persisted scheduler state on restart and assert that the first poll with no new observation makes no durable write.

Rule 1: no suspicious copying/adaptation or foreign attribution marker found in the diff; TeslaMate source was not opened.
