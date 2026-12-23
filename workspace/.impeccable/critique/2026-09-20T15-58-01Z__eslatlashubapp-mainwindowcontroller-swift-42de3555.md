---
target: Hub native macOS design
total_score: 27
max_score: 40
na_heuristics: 
p0_count: 0
p1_count: 3
target_identity: "file:/Users/owner/dev/source/teslatlas-service/hub/macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift"
target_fingerprint: "sha256:9e5dbf9f91ce2154d2eb203aa03264bdbdf526399399381447e6bffaa9f4b0e1"
target_path: /Users/owner/dev/source/teslatlas-service/hub/macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift
timestamp: 2026-09-20T15-58-01Z
slug: eslatlashubapp-mainwindowcontroller-swift-42de3555
closed: true
---
Method: dual-agent (A: /root/design_review · B: /root/design_evidence)

Hub needs a structural redesign to meet the requested contemporary Mac identity. It already uses AppKit; its custom navigation and fixed-width card composition make the main window feel like a tablet dashboard. Keep the service behaviour and replace that shell.

Design specificity: Teslatlas-specific content inside a generic dashboard shell. The strongest existing Mac surface is Logs, with a native toolbar, selectable text and copy/save actions.

| Heuristic | Score / 4 | Assessment |
|---|---:|---|
| System status | 4 | Clear status and transitions |
| Real-world match | 3 | Some implementation terminology |
| Control and freedom | 3 | Good cancellation and recovery paths |
| Consistency and standards | 2 | Peer navigation controls behave differently |
| Error prevention | 4 | Pending states and consequential-action safeguards |
| Recognition over recall | 3 | Clear labels; unclear destination/window distinction |
| Flexibility and efficiency | 1 | Few task shortcuts |
| Aesthetic/minimal design | 2 | Repeated cards and seven-command rows |
| Error recovery | 3 | Useful diagnostics and explicit outcomes |
| Help/documentation | 2 | Onboarding/tooltips, no standard Help menu |
| Total | 27/40 | Acceptable; substantial improvement available |

Scores are expert judgments based on source and safe preview inspection, not fresh end-to-end operational acceptance.

Working well: clear Hub health; restrained colour and existing appearance tokens; native utility windows; existing pending-state, confirmation and unknown-outcome handling. Preserve these behaviours.

Priority issues:

1. P1 — Inconsistent navigation. Dashboard/Vehicles change the content; Diagnostics/Logs/Service Details open other windows despite appearing as peer tabs. Use an NSSplitViewController sidebar and a native NSToolbar. Primary destinations should share the workspace, with optional separate Logs/Diagnostics windows for side-by-side work. Source: HubNavigationBar.swift:45–111; MainWindowController.swift:159–245. Suggested command: impeccable shape.
2. P1 — Fixed desktop layout. Main content stays 588 points wide while the window cannot shrink below approximately 900 points. Diagnostics stretches sparse rows across a wide restored window. Use resizable content regions, native tables and readable detail widths. The observed Diagnostics width was saved geometry, not a proven default-size defect. Source: HubDashboardView.swift:170–189; HubVehicleViews.swift:235–245. Suggested command: impeccable layout.
3. P1 — Vehicle command overload. Seven equally weighted tiles per vehicle put climate, access, wake, lights and horn at the same level. Use a selectable vehicle list and detail pane; group existing commands under Climate, Access and More. Preserve consequential-action confirmations and avoid inventing state-dependent controls without reliable state. Source: HubVehicleViews.swift:80–104. Suggested command: impeccable distill.
4. P2 — Incomplete Mac command surface. Extend menu commands and keyboard shortcuts; provide a discoverable Settings appearance choice and Help. Prefer system controls/materials/semantic colours. Explicitly expose selected navigation state to accessibility. Source: AppDelegate.swift:37–114; HubNavigationBar.swift:81–84. Suggested command: impeccable harden, then polish.

Recommended structure:

| Area | Contents |
|---|---|
| Overview | Hub health, account/data summary and recent activity |
| Vehicles | Native selectable list with a detail pane and contextual commands |
| Activity | Existing activity/log views, retaining copy and save |
| Diagnostics | Check list and selected-check details; optional separate window |
| Toolbar | Contextual Import, account and service actions |
| Settings / Service details | Appearance, existing configuration and technical details |

Visual direction: a quiet desktop utility, compact SF typography, aligned label/value rows, resizable panes, restrained status colour and system-provided toolbar/sidebar materials. AppKit remains appropriate; no framework rewrite is needed. Apple guidance: https://developer.apple.com/videos/play/wwdc2025/310/ and https://developer.apple.com/design/human-interface-guidelines/designing-for-macos .

Cognitive load: moderate (three checklist failures: chunking, minimal choices and progressive disclosure). The green status establishes reassurance; repetitive commands and modal outcomes interrupt it.

Persona risks: power users lack task shortcuts; first-time users cannot predict which navigation items open windows; VoiceOver users lack an explicit selected state on the custom navigation. Full VoiceOver testing remains unperformed.

Minor observations: the appearance moon is prominent while task commands lack menu equivalents; Service Details appears twice on the dashboard; muted small text and system dark-mode behaviour need targeted checks. Compact Mac controls should not be enlarged to iOS touch-target sizes.

Deterministic scan: zero findings, no rules/files reported. The empty result is not proof of native accessibility or layout correctness. Native preview screenshots and source inspection provide the relevant evidence; browser overlays do not apply.

Questions for the next design pass: choose a sidebar workspace (recommended) or a compact utility window; choose the main window and vehicle views first (recommended) or include onboarding and all utility windows in the first pass.
