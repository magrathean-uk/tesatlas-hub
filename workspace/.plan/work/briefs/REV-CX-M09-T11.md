# Brief REV-CX-M09-T11 - the one review of the revived Fleet tests and the scope witness at 2a745183

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `2a745183` (branch `task/M09-T11-fleet-tests`, cut from the Fleet line `task/M09-T19a-fleet-repair-service` at c3a93d47; Fleet is not on main). Review `git diff c3a93d47..2a745183`. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- What it is for: 102 Fleet tests had been parked with an ignore while Fleet was parked. With the Hub's own Fleet grant admitted, they are revived: fixtures now seed Fleet rows through the own-grant path; tests that need vehicle commands or push telemetry stay ignored with a reason that names the ruling (no vehicle command, no telemetry push); and the doctor's `fleetCollectionScopes` check now reads a recorded scope witness instead of failing on every Fleet Hub. Acceptance: the block "### M09-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writer's lists (every test revived, rewritten or still ignored) and evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T11/notes.md`, `evidence.md`, result `result.md`. The contract of the Fleet verbs and states: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`. Claims to be checked, not trusted.
- Reported executing results at 2a745183: 239 fleet tests (3 ignored), 29 diagnostics, 7 readiness, 62 launch agent, 10 readiness command-line tests, 752 collector tests on an earlier commit of the branch, Clippy with -D warnings, the repository gates.

## Task
1. The product code that changed (`src/runtime/diagnostics.rs` and anything else outside tests and fixtures): what does the doctor now accept as proof of the collection scopes, where is that witness written and by whom, and can the doctor now pass for a Fleet login whose token does not carry the scopes (a narrowed refresh, a row written another way, an older row)? The writer names the narrowed-refresh case as a risk: say what catches it and when.
2. The fixtures: do they reach the store only through the own-grant path a production sign-in uses, and is any fixture or helper reachable from a production build (missing `cfg(test)` or feature gate)?
3. The two rewritten tests (`schema_55_cursor_encrypted_fleet_row_stays_refused_unread`, `fleet_preflight_rejects_a_pair_without_the_recorded_scope_witness`): does each still pin the safety property its predecessor pinned, or was a property dropped?
4. The five tests still ignored: is each one really blocked by "no vehicle command" or "no telemetry push", and not by something that should work now?
5. A sample of the revived tests (at least ten, across files): were assertions weakened to make them pass (a looser match, a removed check, an `is_ok` where a value was compared)?

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line. Blocking means: the doctor or the admission can now report a Fleet login as usable when it is not; a fixture path is reachable in production; a revived or rewritten test no longer pins the safety property it was written for. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 2a745183`.
