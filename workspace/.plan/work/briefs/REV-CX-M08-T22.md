# Brief REV-CX-M08-T22 - yes or no on the start-up admission without a whole-store check

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `bfad29e7` (branch `task/M08-T22-serve-start-check`). Review `git diff 878cd3ca..bfad29e7` (two commits, two files: `src/platform/macos_launch_agent.rs` and its tests). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- Why it exists. Since the take-over of the source login landed, every production start of a configured Hub ran `preflight_hub_for_serve` -> `hub_awaits_owner_sign_in` -> `HubStore::catalogue_check` (a full `PRAGMA quick_check` and a SHA-256 of every referenced pack) before the listener opened, only to decide whether the Hub is in the production state `awaiting_sign_in`. On a 2.28 GB store in a lab guest that took 44 to 54 seconds and made the upgrade's 45-second serving check fail; the owner's store also has 19 GB of packs. The change makes the production start decide that admission on a bounded read and leaves the whole-store check to the command-line `preflight`, `doctor`, repair, backup and restore. The rules of that admission were reviewed and approved before: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-SERVICE/findings.md`, contract `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md`. The writer's notes for you (the facts read now, and for each reviewed rule the test that still pins it): `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T22/notes.md`; acceptance: the block "### M08-T22" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`. Claims to be checked, not trusted.
- Reported executing results at bfad29e7: 65 launch agent tests, 11 preflight tests, Clippy with -D warnings, the repository gates.

## Task
1. Does the production start now reach its listener without `quick_check`, without reading any pack and without any other read that grows with the store or the number of packs? Name anything left on that path that does.
2. Does the admission decide exactly as before on every state the reviewed rules cover (no login, a taken-over login awaiting the owner's sign-in, a completed sign-in, an unusable key store, a pending or blocked slot, a Hub with no car)? Is there a state in which the bounded read admits `awaiting_sign_in` where the earlier check refused for a reason that matters to the take-over's safety (not merely "the store is damaged elsewhere")?
3. What does a production start now do with a store that would fail `quick_check` or a pack hash? Is that the same as what a Hub with a completed login did before this change, as the writer says, and can serving from such a store lose a login, send anything to Tesla, or publish wrong history to the phone before another check catches it?
4. The command-line `preflight` and the other verbs still run the whole-store check: confirm with path:line that none lost it.
5. Can the two new tests fail for the faults they are named for?

Answer yes or no. Blocking means: the take-over's admission admits or refuses a state differently in a way that can lose a login or let a wrong login collect; or the start still scans the store. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T22/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: bfad29e7`.
