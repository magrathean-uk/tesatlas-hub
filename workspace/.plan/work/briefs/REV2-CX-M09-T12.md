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
