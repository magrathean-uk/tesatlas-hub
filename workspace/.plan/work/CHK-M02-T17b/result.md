## RESULT CHK-M02-T17b
status: done
summary: Verify failed (exit 65) on a732b0b; the repair round's tests were executed for the first time. Two HubControllerTests cases fail, one of them the new wrapped-timeout test, so finding 2 is not proven closed. Light gates and verify-own-code pass; the diff touches only macos/ and docs/.
check: fail
checked: a732b0bddd0a03af37aa0a5813105a6a06a85817
- Full suite (scripts/test-macos-appkit.sh): FAIL. The wrapper runs xcodebuild -quiet, so only the failing names are logged and overall counts are unavailable. The only failures listed are the two below. The focused rerun (6 tests, with result bundle) gave 4 passed, 2 failed, 0 skipped.
- Open (finding 2): testSetupTimeoutWrappedAsNotQuiescentIsUnconfirmedAndKeepsItsChildTracked times out waiting for its completion (2 s). The completion is delivered only after every child is released (HubController.swift:1641-1655), and the test calls childReaped() only after waiting for it. None of its assertions ran.
- Regression: testHeldRetrySettlesOnceAndALateCallbackCannotRestoreTheGrant fails at HubControllerTests.swift:3152 (deadline is nil, expected the held one). fee53a2 now clears the held retry on a timed-out resumed setup (HubController.swift:4296), and the older M02-T14 test was not updated.
changes: none
verification: git rev-parse HEAD and git status --porcelain: a732b0b, clean, pass. git diff --name-only bfa0f08...a732b0b: macos/ and docs/ only, pass. verify-repository-layout.py, verify-provenance.py, verify-name-policy.py --strict, verify-own-code.py (0 hits), git diff --check: all exit 0, pass. Full AppKit verify under run-job with hostload, heavy slot 1/1: exit 65, FAIL. Focused rerun of the six cases with TESLATLAS_HUB_SNAPSHOT_RESULT_BUNDLE: exit 65, 4 passed, 2 failed.
risks: 1) Because completion waits for the child to be released, the unconfirmed line reaches the caller only once the child is gone; a stalled child shows nothing, which is the stall scenario finding 2 describes. 2) Guards with no negative test: wrapped control_channel_failed (only wrapped commandTimedOut is covered); a non-unconfirmed failure leaving a held retry untouched. 3) Rust suites are not re-run; they stand from bfa0f08 because the diff has no Rust files.
questions_for_g: none
### Findings
1. Unconfirmed resume retains the grant: closed. testOnboardingShowsTheUnconfirmedLineAndDoesNotAdvance passed (asserts no grant, deadline or retry button; HubControllerTests.swift:2657) and the code at HubController.swift:4296 clears the retry. The suite is still red because of the stale M02-T14 test at :3152.
2. Wrapped command timeout bypasses unconfirmed handling: open. The code at HubController.swift:4291 and :4472 looks correct, but its new test fails (HubControllerTests.swift:2604, timeout waiting for completion), so the wrapped path has never passed a test.
3. Documentation overstates timing: closed. docs/operations/collection-windows.md:162-175 now says first supervisor pass at or after 40 s and 55 s, matching src/collection/window/supervisor.rs (lapse_at, handback_by, early handback).
