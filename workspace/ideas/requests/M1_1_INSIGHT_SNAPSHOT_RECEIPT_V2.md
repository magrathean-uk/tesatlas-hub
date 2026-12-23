---
title: Teslatlas M1.1 frozen insight receipt v2
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation
owned_paths:
  - teslatlas-core/src/db/export_snapshot.rs
  - Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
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
  - git diff --check
lightweight_commands:
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::receipt_missing_or_invalid_identity_is_unavailable
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - git diff --check
---

Correct M1.1 on the clean app tip `a4220513`. Extend the Rust-owned frozen
SQLite export with a typed, versioned insight receipt. Read `source_identity`,
`sync_source`, selected-car scope, coverage/newest-source-fact, and a trusted
64-lowercase-hex `vehicle_identity_hash` only from the frozen copy. Ignore raw
vehicle identity. Never emit VIN, credentials, addresses, or labels. Preserve
older optional JSON components.

Swift DTO and mapped `ExportSnapshot` receipt must be optional end-to-end:
older snapshots with no receipt must decode and compile. Do not initialize an
optional DTO into a non-optional Swift property. Rust and Swift tests must
cover valid metadata, missing/invalid source metadata, invalid hash,
selected-car scope, frozen-copy mutation, and backward-compatible missing
receipt.

No UI, Hub, network, Swift SQL, or second live read. Keep snapshot ID and
captured-at as witnesses only; do not claim byte identity for those fields.

Worker gate: run only `lightweight_commands`; never run xcodebuild, simulator or
device builds, full cargo builds/tests, or other expensive validation. Full
`acceptance_commands` run only in the reviewed integration worktree.
