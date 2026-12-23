## RESULT CHK-M02-T17c
status: done
summary: The full AppKit verify failed (exit 65) on two new tests: the wrapped-timeout test and the onboarding stall test. The cause is a product defect: a wrapped `commandNotQuiescent(HubOwnerSignInUnconfirmed)` describes itself with only "A Hub command could not be stopped...", so the unconfirmed line is never shown, even though the controller completes the sign-in while the child is held. Light gates pass. Review findings 1 and 3 are closed and finding 2 is still open.
check: fail
checked: 9763f3000c42c937123de8018e3818b432db7c83
Verify counts: the full wrapper has no result bundle option, so it gave no counts; its failure list was the two tests above and nothing else. The focused rerun with a bundle (8 named tests) gave 6 passed, 2 failed, 0 skipped.
Open finding 2: `isExecutorFailure` at `HubController.swift:488-494` returns true for any non-`HubActionError`. `HubActionError.errorDescription` at `:506-509` then drops the inner text, so the line never reaches the owner. Failing assertions: `HubControllerTests.swift:2663` (all four entry/outcome combinations), `:2723` and `:2734`.
Ordering and holding: the owner stays held with `childHeld` and `preventsQuit` (no failure listed for them). Other outcomes still go through `op.finish` unchanged. Evidence and the full detail are in `.plan/work/CHK-M02-T17c/evidence.md`.
changes: none
verification: `git diff --name-only bfa0f08...HEAD` showed only macos/ and docs/ (pass); `verify-repository-layout.py` exit 0, `verify-provenance.py` exit 0, `verify-name-policy.py --strict` (errors 0), `verify-own-code.py` exit 0 (hits 0), `git diff --check` exit 0 (all pass); `scripts/test-macos-appkit.sh` via `hostload.sh` and `run-job` exit 65 (FAIL, 2 tests); `scripts/test-macos-appkit-focused.sh` on 8 named tests with a result bundle exit 65 (6 passed, 2 failed).
risks: 1) The first full-verify launch was killed by the harness while queued (exit 143, never ran) and was relaunched. 2) The author's report says the owner sees the line followed by the sentence; it is wrong, because the line is absent. 3) A restart record owed to the token would now deliver the unconfirmed completion before recovery settles (untested, unlikely for setup).
questions_for_g: none
### Findings
1. Resumed unconfirmed setup retains the grant: closed. `testHeldRetrySettlesOnceAndALateCallbackCannotRestoreTheGrant`, `testOwnerSignInThatGetsNoAnswerIsUnconfirmedRefreshesStatusAndHoldsNoGrant` and `testAFailureThatIsNotUnconfirmedLeavesTheHeldRetryUntouched` passed; supersede at `HubController.swift:4308-4327`.
2. Wrapped command timeout bypasses the unconfirmed handling: open. The classification, child tracking and immediate settle work, but the text shown is only the not-quiescent sentence. `testSetupTimeoutWrappedAsNotQuiescentIsUnconfirmedAndKeepsItsChildTracked` fails at `HubControllerTests.swift:2663`, and `testOnboardingShowsTheUnconfirmedLineWhileTheTimedOutSetupChildMayStillRun` fails at `:2723` and `:2734`.
3. Documentation overstates the timing guarantees: closed. `docs/operations/collection-windows.md` is unchanged since a732b0b, which CHK-M02-T17b judged closed.
Guard with no negative test: the stale-operation branch (`op.isLive` false) in `finishOwnerSignIn`.
