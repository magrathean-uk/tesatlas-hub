---
title: Teslatlas M2 deep session explorer v2
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: feature-ui
required_base_commit: ACCEPTED_M1_2_INTEGRATION_SHA
require_clean_base: true
denied_sibling_paths:
  - hub
required_controller_commit: d3216d53dd59e3b158b221e72ffec410f374824c
required_completed_tasks:
  - ACCEPTED_M1_2_TASK:ACCEPTED_M1_2_INTEGRATION_SHA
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
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/DeepSessionExplorerTests
  - git diff --check
lightweight_commands:
  - swiftc -parse Teslatlas/Features/Drives/DeepSessionExplorerView.swift
  - swiftc -parse Teslatlas/Features/Charging/DeepChargeSessionExplorerView.swift
  - swiftc -parse TeslatlasTests/DeepSessionExplorerTests.swift
  - git diff --check
required_output:
  - changed files
  - real focused test count and exit code
  - frozen receipt/session provenance evidence
  - accessibility and privacy evidence
---

Dispatch only after accepted M1.2 provides one frozen typed session bundle for
the selected source/car. Build the app-only Deep Session Explorer on that
bundle; do not add a live read, open SQLite from Swift, or mix current detail
reads into a frozen receipt.

Deliver one reachable drive/charge session path using existing detail code:

- shared header with source, vehicle, time range, coverage, freshness, and
  trust label;
- drive route, replay, aligned telemetry, cost, elevation, and provenance;
- charge curve, SoC, power, temperature, AC/DC, cost, and provenance;
- explicit gaps, unavailable fields, omitted denominators, and open/incomplete
  state;
- links from every notable fact to the same snapshot ID and source session.

Reuse existing Drive/Charge models, replay engine, chart geometry, and gap
styling only where they preserve nullable values. Source NULL stays blank or
missing; measured zero stays zero. Sparse timestamps split runs. Open sessions
cannot masquerade as completed. Existing formulas remain in Rust/frozen DTOs;
Swift formats only.

Add and execute focused tests for: one snapshot remaining consistent through
refresh and live mutation; selected session IDs all belonging to the same
snapshot/car; sparse/gapped series; open charge; unknown AC/DC; missing
energy/elevation; no second live read; VoiceOver metric/value/unit/trust/reason;
and no coordinate/address leakage in a default redacted surface.

Link the explorer from existing DriveDetailView and ChargeDetailView so the
screen is not dead code. No Hub, network, AI, Swift SQL, or shell changes.
Worker gate exposes only `lightweight_commands`; no xcodebuild,
simulator/device build, or full test suite until reviewed integration.
