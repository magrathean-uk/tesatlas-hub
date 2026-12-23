---
title: Teslatlas M1.1 frozen insight receipt v7 correction
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation-correction
required_base_commit: b67e1d1e236fe8e57658c167eac64369e8e23426
require_clean_base: false
denied_sibling_paths:
  - hub
denied_sibling_drift_policy: observe
required_controller_commit: 22711ef467a45add419bbcac98f213164ac393cd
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
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::export_components_remain_on_one_snapshot_when_live_mirror_changes
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::export_rejects_invalid_receipt_coverage
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - swiftc -parse TeslatlasTests/LocalIntelligenceSnapshotTests.swift
  - git diff --check
required_output:
  - changed files
  - nonzero focused test counts and exit codes
  - sealed-copy mutation plus explicit live-path rename/open-failure evidence
  - absent-field Swift compatibility evidence
  - scope proof and residual risks
---

Correction only. Prior v6 candidate `29d06d00c49bf09fcdc6f65b5768c00aacf49b87`
had the right product shape but its requested focused selectors matched zero
tests. Do not reuse its commit unchanged. Keep the same five-file scope and
optional typed/versioned `insightReceipt` contract.

The Swift compatibility test must import the app module with the same access
form used by the existing test target (for example `@testable import Teslatlas`)
so the internal response type is compiled and decoded in XCTest.

Make the Rust regression use the existing `after_capture` seam. After the
online backup is sealed, mutate the live database and rename/remove the live
mirror path. The receipt and export must still succeed from the sealed copy;
the test must fail if receipt code reopens the live path. Keep the separate
invalid-coverage test. Keep the Swift XCTest that decodes an older response
with `insightReceipt` completely absent and asserts nil. Do not use JSON null as
the compatibility proof.

Run the two exact focused cargo selectors above and report a nonzero executed
test count for each. Zero filtered tests is failure. Full cargo and Xcode are
integration-only. No UI, Hub, network, Swift SQL, raw vehicle identity, or
other files.
