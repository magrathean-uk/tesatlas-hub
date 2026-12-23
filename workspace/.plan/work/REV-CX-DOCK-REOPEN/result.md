## RESULT REV-CX-DOCK-REOPEN
status: done
summary: Verdict **changes required**. Reviewed `8500da45...d1d97ddb`. Three P2 findings and no P1 findings.
changes: `.plan/work/REV-CX-DOCK-REOPEN/findings.md`, `.plan/work/REV-CX-DOCK-REOPEN/progress.md`
verification: `git show` and `git diff` reviewed, `git grep` source tracing complete, `git diff --check 8500da45...d1d97ddb` passed.
risks: Static review only. No build, test execution or app launch.
questions_for_g: none

### Findings

- **P2** `macos/TesatlasHubApp/TesatlasHubApp/AppDelegate.swift:314` — Clicking the Dock icon during Import History closes the account-management window and opens first-run setup, discarding the connection details already entered.
- **P2** `macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift:410` and `:419` — The helper tests still pass if the Dock reopen callback is removed or the last-window callback ignores the launch gate.
- **P2** `macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift:327` — The panel can post its close notification and pass every assertion while remaining retained. The test never checks that the panel is released before retry or Quit.
