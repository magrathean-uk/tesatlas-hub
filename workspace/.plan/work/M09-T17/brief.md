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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T17

## RESULT M09-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
