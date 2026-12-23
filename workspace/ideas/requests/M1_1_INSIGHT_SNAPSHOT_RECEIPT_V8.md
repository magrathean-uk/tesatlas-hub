---
title: Teslatlas M1.1 frozen insight receipt v8 compile correction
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

Fresh correction for Luna candidate `c80e812699888e88dcafe13711ed0e6622e976be`.
Do not reuse the candidate unchanged. The implementation compiled until the
focused Rust test reached a real test-source error: `renamed_path` is moved by
`std::fs::remove_file(renamed_path)` and then borrowed for cleanup. Borrow it
(`&renamed_path`) or otherwise make cleanup ownership-safe, then rerun the
exact focused selectors. Do not weaken the sealed-copy mutation proof.

Keep the same five-file optional typed/versioned `insightReceipt` scope. The
Rust regression must use `after_capture`: seal the online backup, mutate the
live database, rename/remove the live mirror, and prove receipt/export succeeds
from the sealed copy. Keep invalid coverage. Keep the Swift compatibility test
with `insightReceipt` absent (not JSON null) and `@testable import Teslatlas`.

Only these five owned files may change. No UI, Hub, network, Swift SQL, raw
vehicle identity, or other files. Lightweight gates only in the worker;
integration runs full Cargo/Xcode and focused XCTest once.
