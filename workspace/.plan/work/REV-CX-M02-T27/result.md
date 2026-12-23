## RESULT REV-CX-M02-T27
status: done
summary: verdict: changes-required
reviewed: c3a6379
changes: .plan/work/REV-CX-M02-T27/progress.md only; no product changes
verification: PASS - frozen diff, HEAD and clean worktree inspected; no builds or tests run
risks: runtime behaviour assessed by source inspection only
questions_for_g: none
### Findings
1. P2 - `macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift:264`: Visibility is checked only before calling `update()`. When key/app-active notifications arrive during an in-flight refresh, `update()` sets `refreshPending`; completion then calls `update()` directly at line 481 without rechecking visibility. Minimising or hiding the window before completion therefore starts another status refresh while hidden; closing it does likewise if the app remains running. Fix: distinguish queued automatic refreshes and replay them through `refreshOverviewIfShown()`, discarding them when no longer shown. Preserve explicit initial and operation refreshes.
