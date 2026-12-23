## RESULT REV2-CX-M02-T22
status: done
summary: verdict: changes-required
  reviewed: b36b7ae
  Four previous findings closed; finding 2 remains open.
  Read-only sandbox prevented saving findings.md and progress.md; findings follow below.
changes: none
verification: PASS: git diff --check 1414b60...b36b7ae; verify-own-code.py; verify-provenance.py; verify-name-policy.py --strict; verify-repository-layout.py; three new keys present in all 56 locales. No builds or AppKit tests run.
risks: Behaviour assessed from source; coordinator’s reported six-class PASS was not rerun; before/after screenshots remain the separate landing step.
questions_for_g: none

### Findings

1. **Closed - previously blocking: whole-row selection.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:157`
   The overlay now hit-tests its full frame and sends the selection action on an inside mouse-up. Tests deliver mouse-down/up through content-view hit testing, alternate both rows and assert first-click selection. No implementation fix required.

2. **Open - blocking: an earlier observation can restore stale idle state.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:1766`
   Hold a closed-window reply, press Back, open the collection window, then return to the sign-in page before releasing that reply. Re-entry skips its check because one is in flight. The generation is never invalidated by navigation, so the earlier reply passes line 1774 and restores Done despite the now-open window. No fresh check is queued. The same lost refresh can occur when the owner returns while a check is outstanding.
   **Required fix:** invalidate observations across page visits and retain a pending refresh when an entry/return check encounters an outstanding request. Discard the stale reply and perform one fresh read-only check. Add a held-reply regression covering this sequence and asserting Connect Tesla returns without another navigation or focus change. No polling is needed.

3. **Closed - previously blocking: faulted status shown as healthy.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4291`
   Faulted, unreadable and recovery-pending answers now have distinct outcomes and refusal codes. The page branches on those codes and renders their own notice lines. Added tests cover these cases and recovery to ordinary closed state. No further fix required for the previous finding.

4. **Closed - previously blocking: Back disables closing while Hub runs.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:428`
   Service-running state is independent of idle presentation and survives Back. Busy, authentication and handover restrictions remain. The close tooltip explains that Hub keeps running; corrected tests assert closing remains permitted without service stop/removal. No further fix required.

5. **Closed - previously non-blocking: obsolete operations instructions.** `hub/docs/operations/collection-windows.md:92`
   The guide now describes the healthy notice, Done, returning to set-up and Connect Tesla after opening a window. It agrees with `hub/docs/guides/install-macos.md:46`. No further fix required.

6. **Non-blocking - explicit title-click coverage is missing.** `hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerTests.swift:1773`
   The points cover middle, icon, description, empty space, corner and indicator, but do not explicitly target the title label.
   **Required fix:** add each title label’s centre to the existing alternating-selection mouse test.

The entry-helper change at `hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerEntryTests.swift:108` keeps the tests meaningful. The faulted fixture retains Connect Tesla without opening authentication; the two-call threshold distinguishes observation from sign-in. Accepted-owner and conflicting-owner acquisition assertions remain intact.

DEC-070 rule 1: no suspicious copied/adapted code or added attribution marker found. The own-code gate reports zero hits.

For the backlog: none identified within this re-check.
