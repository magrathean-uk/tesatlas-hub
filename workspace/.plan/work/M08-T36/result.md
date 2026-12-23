## RESULT M08-T36
status: done
summary: The Mac app offers no vehicle action (DEC-246). The vehicle command card, the legacy commands message and the footer note are no longer added to the views. The command code stays, unused. A new test helper asserts that no action button, heading or menu item is offered. The app classes passed through the lane this round.
changes: macos/TesatlasHubApp/TesatlasHubApp/HubVehicleViews.swift, macos/TesatlasHubApp/TesatlasHubAppTests/HubControllerTests.swift, macos/TesatlasHubApp/TesatlasHubAppTests/OnboardingWindowControllerOwnerTests.swift, macos/TesatlasHubApp/TesatlasHubAppTests/OnboardingWindowControllerTests.swift
verification:
- scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests OnboardingWindowControllerOwnerTests, via day-lane: pass, 403 passed, 0 failed, 0 skipped.
- Four gates (layout, provenance, own-code, name-policy --strict): pass, run in round 1 and not re-run this round.
- Notes: .plan/work/M08-T36/notes.md
risks:
- The whole "Vehicle controls" card is hidden, so climate, lock and unlock are gone as well as Wake, Flash Lights and Honk Horn. I read the acceptance's "no action at all" that way.
- The 403 count covers the three classes together in one run; I did not split it per class.
questions_for_g: none
