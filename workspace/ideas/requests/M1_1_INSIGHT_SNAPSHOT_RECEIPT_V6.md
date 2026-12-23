---
title: Teslatlas M1.1 frozen insight receipt v6
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation
required_base_commit: a42205131d09d00a95f9f395ef9dbf554edac47e
require_clean_base: true
denied_sibling_paths:
  - hub
required_controller_commit: d3216d53dd59e3b158b221e72ffec410f374824c
required_completed_tasks:
  - 20260811-061706-Teslatlas-M0-6-Swift-baseline-repair--pa:d0b5b93fcc34e8e95d4dccbc4562ded924e743ed
owned_paths:
  - teslatlas-core/src/db/export_snapshot.rs
  - Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - TeslatlasTests/LocalIntelligenceSnapshotTests.swift
forbidden_paths:
  - Hub/**
  - teslatlas-core/src/db/hub_**
  - teslatlas-core/src/**/*hub*
  - Teslatlas/Networking/TeslatlasHub*
  - Teslatlas/Features/**
  - Teslatlas/App/**
acceptance_commands:
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/LocalIntelligenceSnapshotTests
  - git diff --check
lightweight_commands:
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::export_keeps_receipt_from_sealed_backup_when_live_mirror_changes_after_capture
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::receipt_rejects_invalid_coverage
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - swiftc -parse TeslatlasTests/LocalIntelligenceSnapshotTests.swift
  - git diff --check
required_output:
  - changed files
  - nonzero focused test counts and exit codes
  - sealed-copy mutation/no-second-live-read evidence
  - absent-field Swift compatibility evidence
  - scope proof and residual risks
---

Correct M1.1 on clean app tip `a4220513`. Prior candidate `e0a0ddae` passed
worker/Gemini/integration checks but was rejected by Sol; do not reuse it.

Add an optional, typed, versioned insight receipt to the frozen Rust SQLite
export. Read source identity, source type, selected-car scope,
coverage/newest-source-fact, and only a trusted 64-lowercase-hex vehicle
identity hash from the sealed copy. Ignore raw vehicle identity. Never emit
VIN, credentials, addresses, or labels. Preserve older optional JSON
components and decode the receipt optional end-to-end in Swift.

Source type accepts canonical `teslamate_api` and exactly lowercase ASCII
`[a-z0-9_-]+`. Source identity is not source type: preserve a valid opaque
installation/source identity under its own nonempty bounded grammar. Reject
missing/invalid selected-car metadata, malformed/non-lowercase/non-64-hex
identity hashes, and any negative or reversed coverage/newest-source times.

Add a real regression test using the existing `after_capture` seam: capture the
online backup, mutate or rename the live mirror in the callback, then prove
the receipt still comes from the sealed copy and the export succeeds without a
second live read. The test must fail if receipt code opens the live path after
capture. Add a separate invalid-coverage test. Add a Swift XCTest that decodes
an older export response with the `insightReceipt` field completely absent and
asserts the optional remains nil; a Rust response containing JSON null is not
enough evidence.

Do not weaken the tests by accepting zero filtered tests: each focused command
must execute at least one named test. No UI, Hub, network, Swift SQL, or raw
vehicle identity. Worker gate exposes only `lightweight_commands`; no
xcodebuild, simulator/device builds, full cargo suite, or other expensive
validation. Full acceptance runs only in the reviewed integration worktree.
