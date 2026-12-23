## RESULT FIX-APP-LAYOUT
status: done
summary: Both failures were stale expectations after DEC-246 (no vehicle actions in the Mac app), not a broken layout. I updated the tests and left the view code unchanged. The focused run of HubLayoutIntegrityTests passed 7/7, and the fix is committed as 1dcc1020.
changes: macos/TesatlasHubApp/TesatlasHubAppTests/HubLayoutIntegrityTests.swift
verification: day-lane `scripts/test-macos-appkit-focused.sh HubLayoutIntegrityTests`, 7 passed and 0 failed (the first run failed 2 on my first draft and I corrected it); the four repository gates were not run
risks: testVehiclesAtActualMinimumKeepsFleetCardAndFooterReachableByScrolling no longer asserts that the page needs to scroll; it still checks that the footer and the Fleet card (Aurora) are reachable at 820x590. The renamed card test (now testVehicleCardOffersNoCommandGroupsAndStaysInsideDesktopRow) asserts zero action buttons and that visible labels stay inside the card.
questions_for_g: none
