## RESULT M09-T17
status: done
summary: Completed at f9d7390b. Items 1 to 5 closed with tests. A second sign-in attempt repeats the full route, including service start, and preserves configuration bytes. Evidence: .plan/work/M09-T17/evidence.md.
changes: HubController.swift, OnboardingWindowController.swift and SourceTakeoverFlowTests.swift.
  Item 1, visible reconnect - macos/TesatlasHubApp/TesatlasHubApp/OnboardingWindowController.swift:1288
  Item 2, existing-login recovery - macos/TesatlasHubApp/TesatlasHubApp/OnboardingWindowController.swift:421
  Item 3, TLS health check - macos/TesatlasHubApp/TesatlasHubApp/HubController.swift:5856
  Item 4, ordered status cache - macos/TesatlasHubApp/TesatlasHubApp/HubController.swift:5155
  Item 5, refresh wording - macos/TesatlasHubApp/TesatlasHubApp/HubController.swift:2329
  Item 6, repeat route - macos/TesatlasHubApp/TesatlasHubApp/HubController.swift:5785
verification: PASS scripts/test-macos-appkit-focused.sh for both prescribed selections, through hostload --strict --wait 14400. Final bundle counts: focused 41 passed; wider 435 passed; zero failures or skips. Layout, provenance, strict naming and diff checks passed. Worktree clean.
risks: One focused XCTest QoS warning, documented in evidence.md.
questions_for_g: none
