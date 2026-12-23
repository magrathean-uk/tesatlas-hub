---
title: Teslatlas M3 conditions explorer and metric-coloured replay v2
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: feature-ui-serial
required_base_commit: ACCEPTED_M2_INTEGRATION_SHA
require_clean_base: true
denied_sibling_paths:
  - hub
required_controller_commit: d3216d53dd59e3b158b221e72ffec410f374824c
required_completed_tasks:
  - ACCEPTED_M2_TASK:ACCEPTED_M2_INTEGRATION_SHA
owned_paths:
  - Teslatlas/Features/Settings/EfficiencyHeatmapCard.swift
  - Teslatlas/Features/Settings/EfficiencyLabSheet.swift
  - Teslatlas/Features/Drives/DriveReplayEngine.swift
  - Teslatlas/Features/Drives/DriveTelemetryChart.swift
  - Teslatlas/UI/Views/DriveReplayMapView.swift
  - TeslatlasTests/ConditionsExplorerTests.swift
  - TeslatlasTests/MetricReplayTests.swift
forbidden_paths:
  - Hub/**
  - teslatlas-core/**
  - Teslatlas/App/**
  - Teslatlas/Core/LocalMirror/**
  - Teslatlas/Features/Intents/**
acceptance_commands:
  - swiftc -parse Teslatlas/Features/Settings/EfficiencyHeatmapCard.swift
  - swiftc -parse Teslatlas/Features/Settings/EfficiencyLabSheet.swift
  - swiftc -parse Teslatlas/Features/Drives/DriveReplayEngine.swift
  - swiftc -parse Teslatlas/Features/Drives/DriveTelemetryChart.swift
  - swiftc -parse Teslatlas/UI/Views/DriveReplayMapView.swift
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/ConditionsExplorerTests -only-testing:TeslatlasTests/MetricReplayTests
  - git diff --check
lightweight_commands:
  - swiftc -parse Teslatlas/Features/Settings/EfficiencyHeatmapCard.swift
  - swiftc -parse Teslatlas/Features/Settings/EfficiencyLabSheet.swift
  - swiftc -parse Teslatlas/Features/Drives/DriveReplayEngine.swift
  - swiftc -parse Teslatlas/Features/Drives/DriveTelemetryChart.swift
  - swiftc -parse Teslatlas/UI/Views/DriveReplayMapView.swift
  - swiftc -parse TeslatlasTests/ConditionsExplorerTests.swift
  - swiftc -parse TeslatlasTests/MetricReplayTests.swift
  - git diff --check
required_output:
  - changed files
  - real focused test counts and exit code
  - coverage/confidence and nullable telemetry evidence
  - metric legend/accessibility evidence
---

Dispatch after accepted M1.2 and M1.4 nullable/presence-mask truth, preferably
after M2 because both cards touch `DriveTelemetryChart.swift`. This is a
serial UI card, not a concurrent edit of the same chart files.

Conditions Explorer reuses the existing distance-weighted speed × temperature
heatmap and repeated-route surface, but exposes cohort counts, source
coverage, confidence grade, suppression reasons, and quality flags. It makes
no causal or personal diagnostic claim. Unknown speed/temperature buckets stay
unknown and are never folded into a known condition. Remove or visibly label
the existing 150 Wh/km repeated-route fallback; no unlabelled fallback reaches
the UI.

Metric-coloured replay adds deterministic `route`, `speed`, `power`, and
`elevation` modes to the existing replay. Trusted source samples receive
metric colour; generated samples keep generated styling; uncertain/gap samples
are neutral broken segments; absent values are blank/neutral, never
zero-coloured. Legend, line pattern, and VoiceOver carry meaning without
colour. Scrub synchronizes map, replay time, and chart cursor. Downsampling
preserves extrema, transitions, gaps, and endpoints and respects the existing
sample governor. Elevation mode ships only if M1.2/M1.4 prove sample-level
elevation.

Tests execute real cases for the Conditions evidence gate, unknown bands,
partial coverage, fallback suppression, generated-style precedence, NULL
versus measured zero, gaps, extrema, unit independence, synchronized scrub,
and VoiceOver legend semantics. No Swift SQL, live reread, Hub, AI, or network.
Worker gate exposes only `lightweight_commands`; full acceptance runs once in
the reviewed integration worktree.
