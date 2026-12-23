---
title: Teslatlas M3 conditions explorer and metric-coloured replay
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: feature-ui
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
---

Dispatch after accepted M1.2 and nullable/presence-mask truth. Conditions
Explorer reuses the existing distance-weighted speed × temperature heatmap and
repeated-route surface, but exposes cohort counts, source coverage, confidence
grade, suppression reasons, and quality flags. It makes no causal or personal
diagnostic claim. Unknown speed/temperature buckets remain visible as unknown,
never silently folded into a known condition.

Metric-coloured replay adds deterministic `route`, `speed`, `power`, and
`elevation` modes to the existing replay. Trusted source samples receive metric
colour; generated samples keep generated styling; uncertain/gap samples are a
neutral broken segment; absent values are blank/neutral, never zero-coloured.
Legend and line pattern carry meaning without colour. Scrub synchronises map,
replay time, and chart cursor. Downsampling preserves extrema, transitions,
gaps, and endpoints and respects the existing sample governor.

Elevation mode ships only when the frozen bundle proves sample-level elevation.
Thresholds/ramp formulas are versioned and unit-independent. Tests cover the
conditions evidence gate, unknown bands, coverage partiality, generated-style
precedence, NULL versus measured zero, gaps, extrema, unit changes, and
VoiceOver legend semantics. No Swift SQL, live reread, Hub, AI, or network.

Worker gate: only lightweight syntax/test commands may run before review. Full
acceptance runs once in the reviewed integration worktree.
