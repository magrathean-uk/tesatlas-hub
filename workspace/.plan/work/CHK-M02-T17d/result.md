## RESULT CHK-M02-T17d
status: done
summary: The full AppKit suite passed (exit 0) at 32a354d, run once on the extra slot after waiting for M04-T07 to release it. The wrapper prints no counts, so passed, failed and ignored are not reported. The diff touches only macos/ and docs/, and all light gates pass. 5de3976 closes review finding 2: the wrapped unconfirmed line now shows on both entry points and on the onboarding page, the child stays tracked, and quitting and new work stay refused. Evidence is in .plan/work/CHK-M02-T17d/evidence.md.
check: pass
checked: 32a354d98291dcd19dd400489a20fe69cb511d95
changes: none
verification:
- `git diff --name-only bfa0f08...HEAD`: 59 files under macos/, 1 under docs/ (pass).
- `verify-repository-layout.py` exit 0, `verify-provenance.py` exit 0, `verify-name-policy.py --strict` errors 0, `verify-own-code.py` hits 0, `git diff --check` clean (all pass).
- `scripts/test-macos-appkit.sh` via `hostload.sh run --strict --wait 3600` and `run-job --timeout 4000`: exit 0 (pass). The worktree was still at 32a354d and clean afterwards.
risks:
1. The test wrapper prints no per-test results, so "each named test ran" rests on a full-suite exit 0 with no `-only-testing` filter in the script.
2. The owner reads the unconfirmed line followed by the "could not be stopped" sentence (a deliberate, tested wording choice).
3. `finishOwnerSignIn` changed from `fileprivate` to internal visibility, for the stale-operation test only.
questions_for_g: none
### Findings
- Finding 2 (the unconfirmed line is hidden when wrapped as not quiescent): closed.
  - Code: `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:510` returns the unconfirmed line plus the sentence when the wrapped error is `HubOwnerSignInUnconfirmed`.
  - `testSetupTimeoutWrappedAsNotQuiescentIsUnconfirmedAndKeepsItsChildTracked` (`HubControllerTests.swift:2604`) covers both entry points (configure and signIn) and both no-answer causes. It asserts:
    - the line is in `localizedDescription`;
    - the line arrives while the child may still run, with `childHeld` true, `preventsQuit` true and the owner not idle;
    - the owner is released only after the child is reaped;
    - the line is delivered exactly once.
  - `testOnboardingShowsTheUnconfirmedLineWhileTheTimedOutSetupChildMayStillRun` (`HubControllerTests.swift:2700`) covers the onboarding page: the line is shown while the child may run, the route stays `.legacy`, and the line stays after release.
  - `testAWrappedUnconfirmedSignInReadsAsItsLineAndOtherWrappedFailuresAreUnchanged` (`HubControllerTests.swift:2738`) covers the wording.
- `isExecutorFailure` is unchanged in meaning: `HubController.swift:488` is untouched, and `errorDescription` takes the new branch only for `HubOwnerSignInUnconfirmed`. The same test at line 2738 asserts that a wrapped POSIX error and a wrapped `commandTimedOut` still read as the sentence alone.
- Stale-operation guard (new): `testAnUnconfirmedSignInForAStaleOperationDeliversNothingAndReleasesNothing` (`HubControllerTests.swift:2753`) is a negative test for `finishOwnerSignIn` (`HubController.swift:4198`). A stale operation delivers nothing, settles nothing again, and the later owner stays admitted.
- Findings 1 and 3: closed in the earlier check (CHK-M02-T17c) and unaffected by 5de3976. The full suite passed.
