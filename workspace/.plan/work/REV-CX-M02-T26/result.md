## RESULT REV-CX-M02-T26
status: done
summary: verdict: changes-required
reviewed: 95dedde
changes: .plan/work/REV-CX-M02-T26/{progress.md,evidence.md}; no product changes
verification: PASS frozen HEAD check and git diff 816ab19..95dedde --check; source inspection completed; no builds or tests run
risks: runtime behaviour and crashes not exercised
questions_for_g: none
### Findings

1. [P2] `macos/TeslatlasHubApp/TeslatlasHubApp/ServiceDetailsWindowController.swift:436`: Idle snapshots retain `.running`, so Service Details says “The background collector is running on this Mac” while no collector is running. Fix: retain `betweenWindows` in this view and show the waiting text, including the pending start when available.

2. [P2] `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:6749`: Collection attention is stored without affecting health. A real `ready: true` response with `collectionAttention: "collector_cap_reached"` remains green and says “Hub is running”; the new guard only handles degraded snapshots. This status combination is documented in `src/application/main/readiness_cli_tests.rs:316`. Fix: make collection attention select “Attention needed” regardless of service readiness, and cover the ready-true case.

### For the backlog

New idle strings use English fallbacks only. Supporting evidence: `.plan/work/REV-CX-M02-T26/evidence.md`.
