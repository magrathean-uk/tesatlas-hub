---
title: Teslatlas M1.1 frozen insight receipt v3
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

Correct M1.1 on clean app tip `a4220513`. Add an optional, typed, versioned
insight receipt to the frozen Rust SQLite export. Read source identity, source
type, selected-car scope, coverage/newest-source-fact, and only a trusted
64-lowercase-hex vehicle identity hash from the sealed copy. Ignore raw vehicle
identity. Never emit VIN, credentials, addresses, or labels. Preserve older
optional JSON components and decode the receipt optional end-to-end in Swift.

Source-type validation must accept the canonical fixture `teslamate_api` and
the documented safe grammar: non-empty lowercase ASCII letters, digits,
hyphen, or underscore. Add tests for valid metadata, missing/invalid source,
invalid hash, selected-car scope, missing receipt compatibility, and a
frozen-copy mutation that cannot change the captured receipt.

No UI, Hub, network, Swift SQL, or second live read. Snapshot ID/captured-at
remain witnesses only.

Worker gate: run only `lightweight_commands`; never run xcodebuild, simulator or
device builds, full cargo builds/tests, or other expensive validation. Full
acceptance runs only in the reviewed integration worktree.
