## RESULT M02-T27
status: done
summary: Review finding 1 is fixed. A refresh queued by a key or active notification while one is in flight is now an automatic one, and it replays through `refreshOverviewIfShown()`. It is dropped if the window is hidden or minimised by completion. Initial and operation refreshes still replay unconditionally. The new test holds a status read, posts the notification, hides the window, releases the read, and checks there is no second status read.
changes: macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift, macos/TeslatlasHubApp/TeslatlasHubAppTests/HubOverviewRefreshTests.swift (commit 24a43dd)
verification: `scripts/test-macos-appkit.sh` via hostload (HEAVY_BUILD_SLOT=hub, nice 12) at 24a43dd: only the known 8 DevelopmentEventLogTests failed; the new and existing refresh tests passed. The lint command: ARCHITECTURE.md has no lint entry, so I did not run one. No negative run: I did not run the new test against the old code.
risks: none
questions_for_g: none
