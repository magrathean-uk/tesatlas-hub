# Brief REV2-CX-M09-T12 - the one yes or no after the repair of the Fleet set-up screens

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `7911217e` (branch `task/M09-T12-fleet-app`, on the Fleet line, not on main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your first review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T12/findings.md` (reviewed beb8144b; changes required: B1 to B5 and five notes). The lead's rulings, twelve points: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/repair.md`. Two rulings differ from your first reading and are the standard now: B2 is ruled not a defect (a URL with its default port or the path "/" is the same URL, and WebKit reports navigations in that form; only a comment and refusal tests were to be added), and B3 is met by moving the cost consent before the Tesla sign-in (the service contract's verbs are unchanged; section 10 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md` carries a note).
- The repair's own commits, in order: a45b89b2 (B5), 8c92eb0d (note 2), 344cb676 (B2 tests), 621974c5 (note 1), 8d3ea790 (note 3), b32642d0 (B3), c8485175 (B4), 4e2904e7 (note 5), 9152211f (note 4), 46d15b63 and 7911217e (B1), 29b8a151 (the token-paste method removed), 9c065134 (English lines). Between them, b196272d merges the Fleet line with main into this branch; that merge was reviewed separately (your REV-CX-M09-T19c) and is not part of this question, so read the repair commit by commit.
- The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/repair-notes.md` (the secret's lifetime per path, the consent record's shape, the routes checked for B5). Its stated limits: the quit path is tested by calling the handler directly; a failed configuration write between the pause and the start is not injected by a test; the typed secret still exists in AppKit's own field string and one transient Swift string, which Swift cannot erase.
- Reported executing results at 7911217e: 545 AppKit tests passed, none failed, one skipped (FleetSignInFlowTests 42, FleetOnboardingRecoveryTests 7, OnboardingWindowControllerTests 161, OnboardingHubControllerTests 27, HubControllerTests 242, and four more classes); the four repository gates.

## Task
Judge only the repair against the first review and the rulings. Answer yes or no.
1. The secret (point 1): is the field cleared at the start of every command, and is the one copy for the wait between begin and the redeem held only in a wiping buffer that the attempt owns and wiped on every way the attempt can end (the twelve paths the ruling names)? In 7911217e a new sign-in reads the typed secret before it ends the previous attempt: can two attempts share a copy, or a copy survive that hand-over?
2. Consent (points 3 and 4): can `begin`, the redeem, `discover` or `activate` run on any path without a consent record that matches the figures in effect, including a return in each waiting state and a Hub whose configuration is already Fleet with an interval above zero? When no record matches, is the interval set to 0 before anything else, and what happens when that write or the pause fails: does the route stop, or go on to sign-in? Does the consent record hold any secret?
3. The switch (point 5): with it off, does any route of the built app render a Fleet screen (the preview environment, an explicit first route, navigation, a restored state)?
4. Points 2 and 6 to 11: is each met as ruled? For point 8: are the figures the consent page states read exactly from the configuration, and does the page refuse acceptance when one cannot be read? For point 11: is any production path left that accepts a pasted Fleet token?
5. Fences: do the repair's own commits change any Rust file, the code in `HubController.swift` that starts the service or runs its preflight (calling it is allowed), `AppDelegate.swift`, `main.swift`, `HubRenameMigration.swift` or `HubLaunchAgent.swift`? Where does the quit path hook in?
6. Tests: can the tests named for the per-path wipe, for "no call before consent on any return" and for the missing consent record fail for their faults? Does any new test steal focus, use the general pasteboard, play a sound or show a real alert?

Blocking means: a ruling is not met; the secret is kept beyond its attempt in app-owned storage; a request that Tesla bills or a resumed collection is possible before consent; Fleet is reachable with the switch off; a fence is broken. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T12/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 7911217e`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M09-T12

## RESULT REV2-CX-M09-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M09-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
