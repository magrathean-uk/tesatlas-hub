---
title: Teslatlas M1.1 frozen insight receipt v5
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

Source type accepts canonical `teslamate_api` and exactly lowercase ASCII
`[a-z0-9_-]+`; reject missing/empty/uppercase/other characters. Source identity
is not source type: preserve a valid opaque installation/source identity under
its own nonempty bounded grammar and reject missing/invalid identity without
applying the source-type grammar to the wrong field. Reject missing/invalid
selected-car metadata and malformed/non-lowercase/non-64-hex identity hashes.

Add a deterministic test that captures the online backup, mutates the live
mirror after capture, and proves the receipt returned from the sealed copy is
unchanged and no second live read occurs. Test missing receipt compatibility for
older responses. Swift DTO and `ExportSnapshot` component remain optional at
every layer; Swift must not fabricate source, vehicle, coverage, or freshness.

No UI, Hub, network, Swift SQL, or raw vehicle identity. Worker gate: only
`lightweight_commands` are visible to implementation workers. No xcodebuild,
simulator/device builds, full cargo suite, or other expensive validation. Full
acceptance runs only in the reviewed integration worktree.
