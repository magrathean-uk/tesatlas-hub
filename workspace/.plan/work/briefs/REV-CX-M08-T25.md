# Brief REV-CX-M08-T25 - the one review of the Start preflight without a whole-store check

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `94f89fa4` (branch `task/M08-T25-start-preflight`, two commits on top of 1a543384, which is on main). Review `git diff 1a543384..94f89fa4` (three files: `src/application/main/dispatch.rs`, `src/platform/macos_launch_agent.rs` and its tests). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- Why it exists. The Mac app's Start runs the command-line `preflight` with a 30-second limit. Until this change `preflight` ran the whole-store check (`catalogue_check`: a full `PRAGMA quick_check` and a SHA-256 of every referenced pack), once through `hub_awaits_owner_sign_in` and again when credentials are present. On the owner's store (2.1 GB, 19 GB of packs) that cannot finish inside the limit. M08-T22 (on main, reviewed by you as REV-CX-M08-T22) already made the service's own production start decide on bounded reads; this change does the same for the verb the app's Start uses. The acceptance is the block "### M08-T25" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`; the writer's task note is `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/start.md`, its notes `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/notes.md`.
- The writer's own stated risks: `selected_credentials_admitted` repeats the credential decision of `inspect_hub` (`src/runtime/diagnostics.rs` was outside its files); the new tests read with `open_read_only`, not the verb's immutable snapshot; a pending or blocked Owner slot is pinned only at the level of the admission rule.
- Reported executing results at 94f89fa4: `cargo check --locked --all-targets`; lib tests `preflight` 14 passed, `macos_launch_agent` 68 passed, `production_start_admission` 3 passed; Clippy with -D warnings; the four repository gates. The two damage tests failed on the old code and pass on the new.

## Task
Correctness only. This is the one review of this change: list every defect class now.
1. Does `preflight` now answer, in both branches (a Hub that awaits the owner's sign-in, and credentials present), without `quick_check`, without opening any pack and without any other read that grows with the store or the number of packs? Name anything left on its path that does, with path:line.
2. Are the answer and every refusal (state, code, text, exit status) unchanged for every state the app shows? The answer moved into the library (`start_preflight`) and repeats the credential decision of `inspect_hub`: is that repetition exact for every state, including a pending or blocked Owner slot, an unusable key store and a refused or unknown refresh? Is there a state that the old `preflight` refused and the new one admits, or the reverse, other than the stated one (a store that fails only `quick_check` or a pack hash)?
3. The stated decision change: what does Start, and then the service, do with a store that would fail `quick_check` or a pack hash? Can that lose a login, send anything to Tesla or publish wrong history before another check catches it? Is it the same as what the service's own start does since M08-T22?
4. The whole-store form of `hub_awaits_owner_sign_in` is removed: confirm that no caller needed it, and with path:line that `doctor`, backup, restore and repair still run the whole-store check.
5. The app reads `preflight` in Swift (unchanged here; read it at this commit): does any change in output, exit status or timing make the app show something different for a state, apart from Start no longer timing out?
6. Can each new test fail for the fault it is named for? Do the writer's two stated test limits leave a path of the verb that no test exercises and that could open a pack?

Blocking means: an answer or a refusal changes for a state the app shows, other than the stated one; the verb still scans the store or opens a pack; a state is admitted that can lose a login or let a wrong login collect. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 94f89fa4`.
