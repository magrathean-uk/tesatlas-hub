# Brief M09-T17 - third run: what the independent reviewer found still open on the Mac app side

## Context
- Your repair is commit 78bfb83a on `task/M09-T05-migration-app-path`, in the worktree `/Volumes/4TB/dev/worktrees/hub/M09-T05`. Continue there, on top of it.
- The independent yes-or-no: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M09-APP/findings.md`. B2, B3, B5, S1, S3 and N4 are accepted as fixed. S2 is not fixed (its R1), and five notes follow. The review rounds for this path are used; the lead has ruled which of the remaining points are done now, and checks this run by its diff and its tests.
- The contract with the service is unchanged: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md`.
- Build and test exactly as in your second run, with `--wait 14400` on hostload and counts from the result bundle.

## Task
1. S2 (the reviewer's R1): make the reconnect reachable by a person. In the awaiting-take-over state the server connection form is shown, so that after an app restart or a dead SSH session the user can connect again, the app rechecks that the source is stopped, and only the take-over step resumes (never the import). With password sign-in the reconnect asks for the password again: an empty or remembered password is never sent, the password is never persisted, and it is cleared as S3 requires. A failed reconnect is shown to the user; nothing fails silently. The reconnect text and the Reconnect button appear where they act. Replace the test that fills hidden fields through `connectToSourceForTests` with one that goes through the visible form's controls.
2. Reviewer note N3: when `status` shows that the Owner slot already holds a login that is not the taken-over one, or that a login appeared after a crash just after sign-in, the onboarding moves on to verification (the Hub has a working login) and does not leave the user with no way forward.
3. Reviewer note N5: the readiness check on the route to sign-in must work for a Hub whose listener uses TLS or a private-network bind. Use the way the app already checks such a Hub elsewhere; do not read only a top-level `bind` over plain http.
4. Reviewer note N1: a `status` reading taken before the take-over was committed must never overwrite a newer take-over state in the shared cache. Order the readings, or accept only the transitions the stored facts allow.
5. Reviewer note N4 (the wording): for `attempt_recorded` the outcome is not known yet. Say that the Hub is refreshing the login now and that the source application must stay stopped; advise a new sign-in only for `sign_in_required`.
6. Reviewer note N2 is left as it is: a route that failed part-way is run again in full. Make sure a second run cannot damage the configuration it wrote the first time, and say in the RESULT what a second run does.
7. Tests for items 1 to 5 in `SourceTakeoverFlowTests.swift`, none of which force the outcome they claim to prove.

## Constraints
- Only `HubController.swift`, `OnboardingWindowController.swift`, `SourceDiscovery.swift`, `SourceTakeoverFlowTests.swift` and localisation resources if the helper needs them. No Rust changes.
- Everything S3 established stays true: no key, password or take-over input is logged, written, kept in defaults or left in a retained object, and the app's own buffers are wiped on every path.
- No Keychain call of any kind on this Mac. No Tesla traffic, no SSH to a real server. Install nothing. Commit after every state that builds, with conventional messages and pathspecs. Never push or merge. UK English, no em dashes; the source program is "the source application" in text shown to users.

## Done when
- Items 1 to 5 are closed with tests, item 6 is answered, the focused run and the wider run pass with counts from result bundles at your final commit, and the RESULT names that commit with path:line per item.
