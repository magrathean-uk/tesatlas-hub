## RESULT M02-T15
status: done
summary: The provider screen now lists the owner sign-in (Legacy) first and selected by default, with no "recommended" wording. Fleet is second and unchanged. Two lines changed in all 56 locales, each translated, and the unused key `hub.OnboardingWindowController.895.1994` is removed everywhere (nothing read it). English key count is 733 (734 - 1). Committed as 825b6d2 on `task/M02-T15-owner-sign-in-first`.
changes: macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift, macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings (56 files), macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerOwnerTests.swift, macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift. `provenance-manifest.json` is unchanged because no tracked file was added.
verification: `scripts/test-macos-appkit-focused.sh OnboardingWindowControllerTests HubLocalizationTests` run once at 825b6d2 through run-job and hostload (extra slot): PASS, exit 0. The log prints no per-test counts, only `test-macos-appkit-focused: PASS`. Log is in `/Volumes/4TB/dev/jobs/teslatlas-service/M02-T15-verify/`. `plutil -lint` passed on all 56 string files.
- Acceptance line 1 (owner sign-in first and default, Fleet reachable and unchanged), in OnboardingWindowControllerOwnerTests:
  - `testProviderPageOffersTheOwnerSignInFirstAndSelected` checks the order, the default selection, no "recommended" and no "Legacy Token".
  - `testContinueFromTheDefaultProviderGoesToTheOwnerSignIn` checks Continue lands on the owner sign-in route.
  - `testTheFleetPathStaysReachableFromTheProviderPage` selects Fleet, continues, and sees the unchanged "Set Up Fleet" page.
- Acceptance line 2 (every line in all 56 locales, non-empty, unused key removed):
  - `testEveryBundledLanguageContainsTheCompleteGUIAndPluralTables` pins 733 keys and identical key sets in all 56 locales.
  - New `testTheOwnerSignInFirstLinesAreTranslatedInEveryLocale` checks the removed key is gone, both lines are non-empty in all 56, and non-English locales are not copies of English.
risks: 1) `OnboardingWindowControllerTests.swift` is outside this block's `files:` and still pins the page title "Connect with a token" (key 592.1921), so I left that title alone. The choice card now reads "Owner Sign-in" while the next page's title still says "token". 2) I could not read per-test counts from the log, so the pass rests on the script's PASS and exit 0. 3) Translations are my own and have had no native-speaker check.
questions_for_g: Should the next-page title "Connect with a token" and the other "Legacy token" wording (the account menu and status) become "Owner sign-in" in a follow-up task that can edit the pinning tests?
