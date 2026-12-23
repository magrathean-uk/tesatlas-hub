# Brief REV2-CX-M08-T16 - yes or no on the repaired hand-over readiness fix at 9428561d

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `9428561d` (branch `task/M08-T16-handover-readiness`). This round covers the repair only: `git diff c73399b3..9428561d` (two commits: Rust in `src/platform/name_migration/cli.rs`, `src/platform/macos_launch_agent.rs` and their tests, doc comments in `hand_over.rs`; Swift in `HubRenameMigration.swift` and its tests). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of c73399b3: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T16/findings.md` (B1, S1, S2, S3, notes). What the writer was told: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/repair.md`. The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`. Claims to be checked, not trusted.
- A lab-guest run of the earlier head c73399b3 with the real builds (`/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, Part 3) passed its five cases and showed two things the lead wants your reading of in the repaired code:
  - every first hand-over took about 31 seconds, because the job was bootstrapped and then at once restarted with `kickstart -k`, which launchd held back for its 30-second throttle;
  - after a successful Try Again the app finished launching with no window until it was opened again.
- Reported executing results at 9428561d: 80 `name_migration` and 57 `macos_launch_agent` library tests, 16 of 16 `HubRenameMigrationTests`, Clippy with -D warnings and the repository gates pass. A lab-guest rerun at this commit is in progress and is not yours to settle.

## Task
1. B1: is every wait on the confirmation now bounded from the caller's side, in the Rust step and in the app, with nothing killed or signalled, and with the note, the earlier LaunchAgent file and the service left as they are at the limit? Can any call the step makes (the start, the probe, the reload, the checks) still block past the limit? What does a Try Again do while an earlier run is still alive?
2. S2: an already serving current job is not restarted; a job that is not serving is. Follow the fresh hand-over (the current job was never loaded): after the bootstrap, does the code restart the job it has just started before that job has had time to serve, and so meet the 30-second throttle again? Say what the sequence of launchd requests is in that case.
3. S3: the reload when the loaded job's program differs from the installed one. Can it unload a job and then fail to load the new one, leaving no service; what does the owner see then; does it act only in that case?
4. S1: the comments, names and the new test claim only what is checked.
5. The app after Try Again: on a successful second run, does the app go on to show its main window, in the code as it is at 9428561d?
6. Anything the earlier reviews established that this repair weakens (the claim fence, the earlier service stopped before data moves, the earlier LaunchAgent file removed only after the start is confirmed, no Keychain call added, a late helper never killed).

Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start or an app that does not open; or have collection run outside a window. Anything else is a note, five at most.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T16/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this fix. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 9428561d`.
