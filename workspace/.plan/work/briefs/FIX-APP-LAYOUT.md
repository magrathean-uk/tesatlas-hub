# Brief FIX-APP-LAYOUT - two Mac app layout tests fail on main cc799372

The full Mac app run on main cc799372 (966 tests): 964 pass, 2 fail, both in HubLayoutIntegrityTests:
- testThreeCommandGroupsFitAlignedDesktopRows: XCTAssertEqual failed ("0") is not equal to ("3").
- testVehiclesAtActualMinimumKeepsFleetCardAndFooterReachableByScrolling: XCTAssertGreaterThan failed ("473.0") is not greater than ("590.0").
Result bundle: /Volumes/4TB/dev/jobs/teslatlas-service/appkit-cc799372/out/tests.xcresult.
Likely cause to confirm: M08-T36 (DEC-246) removed vehicle actions from the Mac app, so the command groups and the vehicles page height the tests expect no longer exist. Decide per test: if the product is right (DEC-246: the Mac app shows no vehicle actions), update the test to the current layout while keeping what it protects (rows aligned, Fleet card and footer reachable by scrolling at minimum size); if the layout is really broken, fix the layout.
Files: macos/TesatlasHubApp/TesatlasHubAppTests/HubLayoutIntegrityTests.swift and, only if the layout is broken, the view file it names.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 6 for AppKit, rule 12 built-in display, rule 13). The owner is at the Mac now, so one focused run of HubLayoutIntegrityTests through the day lane is allowed (capped at 20 minutes). Commit with pathspecs. Notes in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-APP-LAYOUT/notes.md. End with the RESULT block.
