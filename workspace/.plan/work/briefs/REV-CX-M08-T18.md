# Brief REV-CX-M08-T18 - yes or no on the refusal of vehicle actions on main

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `3d6e4ea3` (branch `task/M08-T18-refuse-vehicle-actions`). Review `git diff 650be4f3..3d6e4ea3` (one commit, seven files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- Why it exists. The programme's rule is that the Hub sends no vehicle command at all. A review of the Fleet line found that a running service could still execute `control <action> --confirm`; that was fixed there (commit 4d4e825f, confirmed fixed by its reviewer). The same hole exists on main for the Legacy service, and main is what gets installed, so this commit ports the Legacy part to main: the command line refuses a vehicle action before it loads the configuration, and the resident control socket's Legacy executor refuses as its first statement. The Fleet executor's refusal stays on the Fleet line. Task note: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T18/start.md`. The writer's survey of every caller of the send functions: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T18/notes.md`. Claims to be checked, not trusted.
- Reported executing results at 3d6e4ea3: six library tests of the control path including `m09_t19_the_legacy_service_refuses_every_vehicle_action_inside_an_open_window`; the command-line test `legacy_hub_refuses_every_vehicle_action_at_the_command_line`; nine binary control tests; Clippy with -D warnings; the layout, provenance and name-policy gates.

## Task
1. Is every vehicle action (every mapped action and wake) refused before any token is read and before anything is sent, at the command line and in the running Legacy service, inside an open collection window too?
2. Check the caller survey line by line against the code at 3d6e4ea3: is there any reachable caller of a send function for a vehicle action that the survey misses (another verb, the operator channel, the API server, a test double left reachable in production builds, a feature flag)?
3. Does the open-window test drive the real path of a running service and assert that nothing was sent, and can it fail for the fault it names?
4. Is anything else changed that should not be: reads, polling, the live stream, the receipts of refused actions, the answer codes that the Mac app parses?

Answer yes or no. Blocking means: a vehicle command can still be sent from main. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T18/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 3d6e4ea3`.
