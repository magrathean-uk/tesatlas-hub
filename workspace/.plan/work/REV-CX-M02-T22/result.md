## RESULT REV-CX-M02-T22
status: done
summary: verdict: changes-required
  reviewed: 1414b60
  Independent Codex review of Sonnet’s change completed: four blocking findings and one non-blocking finding.
  Read-only sandbox prevented saving findings.md and progress.md under .plan/work/REV-CX-M02-T22; findings follow here.
changes: none
verification: PASS: frozen HEAD confirmed; git diff --check 1c7aa56...1414b60; verify-own-code.py; verify-provenance.py; verify-name-policy.py --strict; read-only 56-locale and removed-key checks. No builds or AppKit tests run.
risks: Mouse behaviour assessed from source and G’s screenshots; repair needs executing AppKit checks. Before/after screenshots remain the separate landing step.
questions_for_g: none

### Findings

1. **Blocking - whole-row selection remains unfixed.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:2386`
   The row still overlays a native radio button whose cell tracks its radio/title content. Constraining its frame to the card does not make the entire card trackable. This change only suppresses its focus ring; the click handling G reported remains unchanged.
   **Smallest fix:** give the overlay full-bounds mouse hit testing and tracking, preserving the existing selectors and selected-card rendering. Add the required mouse-down/up regression test at each row’s middle and empty space, alternating selections and checking the first click. Cover icon, description and visible indicator too; `performClick` or calling `selectFleet` directly bypasses this defect.

2. **Blocking - the idle state does not follow the window state.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:1683`
   `signInIdle` becomes true only after a failed sign-in attempt and remains latched until navigation. Opening a collection window while this page remains visible leaves **Done** and no **Connect Tesla**. Conversely, entering the page for an already-running, closed-window Hub initially offers sign-in until clicked. Closing and reopening set-up is a workaround, not the required open-window behaviour.
   **Smallest fix:** initialise and refresh this presentation from a read-only window-status observation, clearing idle when the window opens or the service becomes unavailable. Test entry with an already-running closed window and closed-to-open transitions without recreating the page. The new “open-window” test at test line 1511 uses preview mode and never exercises this transition.

3. **Blocking - a faulted window becomes a healthy success notice.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:1669`
   The new branch assumes `window_closed` means healthy idle. However, `HubController.swift:4265` maps every successful non-open response, including `{"phase":"closed","faulted":true}`, to that refusal. The new UI therefore hides a fault requiring renewed trust behind “Hub is set up and running”, removes sign-in and offers Done. Malformed successful output is also treated as closed.
   **Smallest fix:** retain a typed window outcome that distinguishes ordinary no-open-window state from faulted or invalid status, and branch on that outcome or stable refusal code. Comparing the code alone cannot repair the current upstream conflation.
   The text comparison at line 1680 matches in all 56 current locales because both sides use the same catalogue entry. Other refusal translations are distinct, so service-not-running and ordinary start failures remain errors. Nevertheless, presentation text should not decide state. Add healthy-closed, faulted, malformed, service-not-running and start-failure cases.

4. **Blocking - closing becomes disabled again while Hub still runs.** `hub/macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:390`
   First-run cancellation is permitted only while `signInIdle` is true. Back clears that flag, disabling the close button although the service continues running. The new test at `hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerTests.swift:1507` explicitly pins this incorrect behaviour.
   **Smallest fix:** track confirmed service-running state independently of the current page’s idle presentation. Preserve busy/authentication/handover restrictions, but allow closing after Back once Hub runs, with an explanation that closing leaves it running. Correct the test and assert no service stop or removal.

5. **Non-blocking - operations instructions describe the removed action.** `hub/docs/operations/collection-windows.md:92`
   The guide still promises the old error line and, at line 98, tells the owner to press **Connect Tesla** again while the idle page now shows **Done**.
   **Required fix:** the coordinator should update these first-start steps to the repaired presentation and re-entry route, consistent with `docs/guides/install-macos.md`. This file is outside the author’s stated write fence.

Additional review evidence:

- From a non-idle page with an open window, **Connect Tesla → configureLegacy → startLegacySignIn → requireOpenWindow → openTeslaLogin** remains intact. Done calls completion; the real completion handler closes set-up without stopping the service.
- Focus-ring suppression, Fleet wording, privacy wording, centred sign-in header, notice cards with icons and the shared Back style satisfy their respective requirements.
- All six new keys exist in all 56 locales; all four removed keys have no runtime references. No substantive weakening of existing assertions was identified. New presentation assertions would reject the previous implementation, but omit the state-transition and row-click cases above.
- Entry, EntryTests2 and Owner files extend `OnboardingWindowControllerTests`, so the reported class selector includes them. Static inspection identifies no expected new failure there. `OnboardingHubControllerTests` is separate and exercises unchanged controller behaviour; no expected new failure was found.
- DEC-070 rule 1: no suspicious copied/adapted code or added attribution marker found; the mechanical own-code check reports zero hits.
