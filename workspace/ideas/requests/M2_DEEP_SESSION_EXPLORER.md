---
title: Teslatlas M2 deep session explorer
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: feature-ui
owned_paths:
  - Teslatlas/Features/Drives/DriveDetailView.swift
  - Teslatlas/Features/Drives/DriveTelemetryChart.swift
  - Teslatlas/Features/Charging/ChargeDetailView.swift
  - Teslatlas/Features/Charging/ChargeDetailSupport.swift
  - Teslatlas/Features/Drives/DeepSessionExplorerView.swift
  - Teslatlas/Features/Charging/DeepChargeSessionExplorerView.swift
  - TeslatlasTests/DeepSessionExplorerTests.swift
forbidden_paths:
  - Hub/**
  - teslatlas-core/**
  - Teslatlas/App/**
  - Teslatlas/Core/LocalMirror/**
  - Teslatlas/Features/Intents/**
acceptance_commands:
  - swiftc -parse Teslatlas/Features/Drives/DeepSessionExplorerView.swift
  - swiftc -parse Teslatlas/Features/Charging/DeepChargeSessionExplorerView.swift
  - swiftc -parse Teslatlas/Features/Drives/DriveDetailView.swift
  - swiftc -parse Teslatlas/Features/Charging/ChargeDetailView.swift
  - git diff --check
lightweight_commands:
  - swiftc -parse Teslatlas/Features/Drives/DeepSessionExplorerView.swift
  - swiftc -parse Teslatlas/Features/Charging/DeepChargeSessionExplorerView.swift
  - git diff --check
---

Dispatch only after accepted M1.2 provides one frozen `sessionBundle` for the
selected source/car. Build the app-only Deep Session Explorer on top of that
typed bundle; do not add another live read or open SQLite from Swift.

Deliver one coherent drive/charge session path: shared header with source,
vehicle, period, coverage, and trust; drive route/replay/aligned telemetry,
cost, elevation and provenance; charge curve/SoC/power/temperature/AC-DC/cost
and provenance. Every visible metric links to the frozen session receipt and
shows unavailable/partial state with reason and denominator.

Reuse existing Drive and Charge detail models, replay engine, chart geometry,
and gap styling only when they preserve nullable values. A source NULL remains
blank/missing; measured zero remains zero. Sparse timestamps split chart and
route runs. Open/incomplete sessions cannot masquerade as completed. Do not
duplicate drive/charge formulas in Swift. Keep route governor/sample caps.

Add focused tests for one snapshot remaining consistent through refresh,
post-capture live mutation, sparse/gapped series, open charge, unknown AC/DC,
missing energy/elevation, VoiceOver metric/value/unit/trust/reason, and no
second live read. No Hub, network, AI, or shell changes.

Worker gate: only `lightweight_commands` are visible to implementation workers.
No xcodebuild, simulator/device build, or full test suite until reviewed
integration.
