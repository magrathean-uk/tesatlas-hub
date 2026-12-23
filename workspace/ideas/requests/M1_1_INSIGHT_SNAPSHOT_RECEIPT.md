---
title: Teslatlas M1.1 insight snapshot receipt
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation
owned_paths:
  - teslatlas-core/src/db/export_snapshot.rs
  - teslatlas-core/src/db/export_snapshot_tests.rs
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

# M1.1 frozen insight receipt

Base is the current clean app tip `a4220513` on `feature/app-local-intelligence`.

Extend the existing Rust-owned online SQLite export snapshot with a typed,
versioned receipt foundation for later local intelligence. Keep the existing
snapshot witness and selected-car scope. Read source identity and source type
atomically from the frozen `sync_metadata` copy (`source_identity` and
`sync_source`); validate identity and return unavailable/null when missing or
invalid. Expose only a trusted `vehicle_identity_hash` value when present: it
must be exactly 64 lowercase hexadecimal characters (a SHA-256 identifier).
Ignore any raw `vehicle_identity` value. Never emit VIN, credentials,
addresses, or labels.

Add receipt fields for contract version, source identity/type, vehicle/car
scope, source coverage/newest source fact derived from the same frozen copy,
and formula-version map. Preserve existing export fields and compatibility for
older optional components. Swift must decode typed fields and carry them in
`ExportSnapshot`; it must not derive or fill them after capture.

Add Rust fixture tests for valid metadata, missing/invalid source/hash metadata,
selected-car scope, and frozen-copy mutation. No UI, Hub, network, Swift SQL, or second
live read. Keep `snapshotId`/`capturedAt` as witnesses; do not claim byte
identity for those fields.
