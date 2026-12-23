# M08-T24 - the Mac app's tests make no sound

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (how heavy commands run on this Mac; lane label M08-T24).

The owner hears macOS alert sounds whenever the Hub's Mac app tests run on his Mac. The cause, found by the lead: the app calls `NSSound.beep()` directly at 25 places when it refuses an action (`git grep -n -E 'NSSound\.beep|NSBeep' -- 'macos/*.swift'` at main), and the tests exercise those refusals. Two test files also send real key or mouse events (`git grep -l -E 'sendEvent|keyDown\(with|performKeyEquivalent|mouseDown\(with|NSEvent\.(keyEvent|mouseEvent)|postEvent' -- macos/TesatlasHubApp/TesatlasHubAppTests`), which AppKit answers with its own sound when nothing handles them. The acceptance is the block "### M08-T24" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.

1. One function for the refusal sound, beside the app's other presentation helpers: in the real app it plays the system sound exactly as today; in a test host (the app already knows when it runs under XCTest, see `HubTestHost`) it plays nothing and counts the call, so a test can still assert that a refusal was signalled.
2. Replace every direct call in the app's sources with it. The real app's behaviour does not change.
3. A test that fails when an app source file calls `NSSound.beep(` or `NSBeep(` anywhere but in that function.
4. The two test files that send real events: make sure nothing they send can end in AppKit's "no responder" sound (a test window that counts instead of beeping, or no unhandled event at all). Say which you chose.
5. Look for the other ways a test could make a sound and list what you find with path:line, fixing what is small: a user notification posted with a sound, a real `NSAlert` shown, a sound file played.

Limits: Swift only, and mechanical. In `HubController.swift`, `MainWindowController.swift` and `OnboardingWindowController.swift` change only the lines that play the sound: another writer works in those files on another branch. No other refactoring. AppKit tests must not steal focus and must not use the general pasteboard. Nobody can listen for you while tests run, so your proof is the counter and the guard test. Verify in one lane entry: the test classes of every file you touched, with counts from the result bundle. Commit after every step that compiles; never push.

Done when: the acceptance holds at your final commit and the RESULT names it, the number of call sites replaced and the classes run with their counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T24

## RESULT M08-T24
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T24/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T24/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T24 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
