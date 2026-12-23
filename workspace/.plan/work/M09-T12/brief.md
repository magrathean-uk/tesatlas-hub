# M09-T12: the lead's ruling after the reviewer's yes-or-no (17 November 2026)

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T12; all eleven rules). The answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T12/findings.md` (reviewed 7911217e). It confirms the secret's ownership and its hand-over, the switch, the removal of the pasted token and the fences, and says no on three points about consent (R1, R2, R3; read them in full, their path:line references are to 7911217e). This was the one yes-or-no. The three points are done now and accepted on the lead's reading of your diff and the lane run. Your worktree `/Volumes/4TB/dev/worktrees/hub/M09-T12` is at 7911217e; the repair's notes are `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/repair-notes.md`.

1. R1, a failed preparation. When no consent record matches and the configuration's interval is above zero, nothing the route does may start or restart the service with that interval: not after a failed pause, not after a failed write of the configuration, not after a failed restore. In that case the route leaves the Hub stopped, says so with the service's or the system's own text, and offers to try the preparation again. The recovery that restarts the service is used only when a consent record matches or the interval on disk is 0. Tests: a failed pause and a failed write on a Fleet configuration with an interval above zero and no record do not restart; with a matching record, or with interval 0 on disk, the recovery runs as before.
2. R3, what was shown is what is accepted. The consent page keeps the figures it rendered. Acceptance records exactly those. If the figures in effect differ from the rendered ones when the owner continues, the page shows the new figures, clears the tick and asks again; nothing is recorded. Test: figures that change while the page is open are never recorded without having been shown and ticked.
3. R2, the figures come from the service. The app no longer reads the figures from the configuration file: any reader of its own can be led astray by a valid spelling it does not know. The service states them: the verb `setup-fleet figures`, which another writer is adding to the Fleet line now. Its contract will be section 12 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`; that writer writes the section first. Do points 1 and 2 first; then read section 12 (if it is not there yet, check again every few minutes with a plain `sleep`; do not guess the fields). The consent page shows exactly what the verb states, the consent record holds exactly that answer and the time, and a record matches only an equal answer. If the verb fails, or states something the page has no line for, the page names it and offers no acceptance. Remove the app's own reader of the figures and its tests of unsupported spellings; keep `needs-from-service.md` current (its item 1 is then met). Tests with the fake runner: the page shows the verb's figures; a failed verb offers no acceptance; a record matches only an equal answer.

Fences as before: no Rust file; in `HubController.swift` not the code that starts the service or runs its preflight (the choice of whether the Fleet preparation calls the recovery is yours to change; the recovery itself is not); not `AppDelegate.swift`, `main.swift`, `HubRenameMigration.swift` or `HubLaunchAgent.swift`. English strings only.

Verify in one lane entry: `nice -n 12 scripts/test-macos-appkit-focused.sh FleetSignInFlowTests FleetOnboardingRecoveryTests OnboardingWindowControllerTests OnboardingHubControllerTests HubControllerTests HubLocalizationTests HubTestDisplayGuardTests` with the counts from the result bundle; all four gates. Commit each point on its own; never push.

Add a section to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/repair-notes.md` for these three points. Done when: the three points hold at your final commit and the RESULT names it and the test for each.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T12

## RESULT M09-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
