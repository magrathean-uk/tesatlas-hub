# Brief REV-CX-M09-T21 - review of `setup-fleet figures`, the verb the consent page trusts

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. The change is one commit, `7c5688bc` (368 lines: `src/runtime/fleet_figures.rs`, the verb's declaration and dispatch, `tests/cli_admission.rs`); review it as it stands at `37ee797a` (branch `task/M09-T19a-fleet-repair-service`, after the line took main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for. The Fleet sign-in route costs the owner money: Tesla bills each request. Before the first billed request the Mac app shows a consent page with the polling cadences, the prices and the monthly cap, and records the owner's acceptance of exactly those figures. The app no longer reads them from the configuration file; it asks the service with this verb, shows exactly its answer, and treats a consent record as valid only for an equal answer. The verb's contract: section 12 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`. The writer's brief and result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T21/start.md` and `result.md`.
- The writer states: the verb reads the configuration through the service's own loader, so every valid spelling of a setting gives the answer the running service uses; it opens no store, sends nothing and writes nothing, whether or not the service runs; refusals `config_unreadable`, `config_invalid`, `fleet_provider_not_selected`, `collector_cadence_invalid`.

## Task
Report every defect class once, with file and line and a concrete failure (state, event, wrong outcome). In particular:
1. Truth of the answer: for every figure in the answer (the collection interval, the six polling cadences, the two prices, the monthly cap), is it the value the running service acts on, by the same code path (defaults, overrides, clamps, unit conversions)? Find any configuration, valid for the service, for which the verb states a figure that differs from what the collector or the cost guard uses, or states a figure the service would refuse to run with. Check the price of a state check and of the vehicle list against what the cost guard counts.
2. Side effects: no store or key file opened, nothing created, no network, no change of state; safe while the service runs and while it does not.
3. The shape: exactly section 12, with no field that could be read as another (cents and dollars, seconds and milliseconds, null and zero). What does a reader that compares two answers for equality see when a default changes in a later version of the service?
4. Refusals: each named refusal is reachable and tested; a configuration the service's loader rejects is never answered with figures.
5. The tests: do they pin the defaults, every override spelling, a non-Fleet configuration and an unreadable one; would a wrong figure fail one of them?
6. Platform: the verb compiles and behaves the same on Linux.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- Correctness only, inside this scope; no style. This is the one review of this change; a repair gets one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 37ee797a`.
