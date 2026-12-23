## RESULT REV-M02-T15
status: done
summary: verdict: approve
  reviewed: 825b6d2
  No blocking findings. Report returned inline because the sandbox prohibits writing findings.md or progress.md.
changes: none
verification: PASS - ancestry, frozen diff inspection, git diff --check, repository-wide key search, Python/plutil validation of all 56 locale tables; no builds or suites run
risks: Preview-only selection inconsistency below; localisation assertions cannot establish translation meaning
questions_for_g: none
### Findings

1. Non-blocking - macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:356.
   The explicit Fleet preview constructs `.fleet` without specifying its provider. The changed default at line 97 therefore assigns `.legacy`. Back returns to the provider page with Owner selected, and Continue opens Owner sign-in, whereas previously Fleet remained selected. Required fix: specify `provider: .fleet` for the Fleet preview and cover Fleet preview -> Back -> Continue. Normal explicit Fleet entry already does this correctly at line 375.

Review evidence:
- Exactly one commit follows fd32e34. Changes comprise the controller, two test files and 56 locale tables.
- Fresh state, provider previews and ordinary provider entry default to Owner. Resumed migration explicitly uses Legacy. Navigation reconstructs state; no persisted onboarding-provider restoration or silent Fleet selection was found.
- Fleet remains reachable through its card and explicit account-menu entry. Its setup implementation is unchanged. Entry tests explicitly navigate to Fleet or invoke its menu item; these are deliberate selections.
- The removed key occurs only in HubLocalizationTests.swift:45 as an absence assertion. No runtime, storyboard, xib or script reader was found.
- All 56 tables parse, contain 733 keys, change exactly the two intended values and remove exactly one key. Other values remain identical, preserving their format specifiers and escapes. Changed values contain no format specifiers or backslash escapes.
- de, fr, ja, ar, hi, ru, zh-Hans and tr were sampled at Localizable.strings:454 and :472. Both lines are real translations with the intended meaning; retained Tesla and Fleet Telemetry names are product names.
- OwnerTests.swift:642 asserts card order, selection and default state; :660 presses Continue and asserts Legacy; :669 invokes Fleet selection, checks selection and presses Continue to Fleet. The Fleet test invokes the selector directly; the card wiring was separately inspected.
- HubLocalizationTests.swift:41 checks 56 locales, non-empty values, English title, absence of “recommended” in the English subtitle, removal of the unused key and differing non-English values. Semantic accuracy requires the manual sampling above.
- Rule 1: no newly added code suggests copying/adaptation, and the diff adds no attribution marker. Context encountered while tracing sign-in: macos/TeslatlasHubApp/TeslatlasHubApp/TeslaAuthWindowController.swift:1 and :10 already attribute Tesla Auth v0.15.0. Those lines are unchanged and outside this diff; no M02-T15 fix required.

Remaining wording inventory, for the follow-up only, not defects:
- macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:623 - “Connect with a token”.
- Same file:641 - “Sign in with Tesla while a collection window is open. Hub never accepts a token.”
- Same file:836 - “Tokens are encrypted on this Mac”.
- Same file:507/:804 and :514/:805 - Fleet placeholders and labels “Access token” and “Refresh token”.
- Same file:1588 - “Complete the Fleet client ID, token, region, and expiry fields.”
- macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift:1252 - “Use Legacy token”.
- Same file:1533 - “Hub will stop and remove its stored Fleet and Legacy credentials. Your collected data stays on this Mac.”
- macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:244 - “Legacy token”, displayed in account summaries and provider-change notices.
- Same file:6103 - “Sign in again; collection can continue until the token expires”, in collection-attention diagnostics.
- macos/TeslatlasHubApp/TeslatlasHubApp/TeslaAuthWindowController.swift:43/:44 - “Tesla returned an invalid token response.” / “Tesla token exchange failed.” These retained error descriptions have no current throw sites.
- macos/TeslatlasHubApp/TeslatlasHubApp/Resources/en.lproj/Localizable.strings:412 - unused retained line “Enter both the access token and refresh token.”
- macos/TeslatlasHubApp/TeslatlasHubApp/DiagnosticsWindowController.swift:391 - adjacent preview diagnostic “Fleet token valid”.
