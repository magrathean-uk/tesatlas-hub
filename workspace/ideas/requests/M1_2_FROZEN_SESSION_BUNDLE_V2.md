---
title: Teslatlas M1.2 frozen session bundle v2
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: data_foundation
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
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::session_bundle
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - git diff --check
---

Base must be the accepted M1.1 receipt integration tip on
`feature/app-local-intelligence`; dispatch only after its receipt, final review,
and integration validation exist. Extend the Rust-owned online SQLite export
with an optional versioned `sessionBundle` for Deep Session Explorer, Conditions
Explorer, Metric Replay, saved-place matching, and Journey Albums.

The bundle and `insightReceipt` come from one sealed SQLite backup. Never issue
a second live read. Preserve old requests and responses when the bundle is
absent. Add an explicit Swift `includeSessionBundle` request flag; missing or
false means no bundle. Carry typed values unchanged through FFI and Swift;
Swift does no SQL, grouping, confidence calculation, or NULL-to-zero mapping.

Bundle contract `m1.2`:

```json
{
  "contractVersion": "m1.2",
  "drivePositions": {"availability":"exact|partial|unavailable", "eligibleDriveCount":0, "includedPositionCount":0, "drives":[{"driveId":0,"positions":[{"id":0,"dateMs":0,"latitude":0,"longitude":0,"speed":null,"power":null,"batteryLevel":null,"elevation":null,"odometer":null,"insideTemp":null,"outsideTemp":null,"presence":{"speed":"measured|missing","power":"measured|missing","batteryLevel":"measured|missing","elevation":"measured|missing","odometer":"measured|missing"}}]}]},
  "chargeSamples": {"availability":"exact|partial|unavailable", "eligibleChargeCount":0, "includedSampleCount":0, "charges":[{"chargeId":0,"samples":[{"id":0,"timestampMs":0,"batteryLevel":null,"usableBatteryLevel":null,"chargeEnergyAddedKWh":null,"chargerPowerKw":null,"chargerVoltage":null,"chargerActualCurrent":null,"chargerPilotCurrent":null,"chargerPhases":null,"idealRangeKm":null,"ratedRangeKm":null,"outsideTempC":null,"batteryHeaterOn":null,"batteryHeater":null,"batteryHeaterNoPower":null,"notEnoughPowerToHeat":null,"fastChargerPresent":null,"fastChargerBrand":null,"fastChargerType":null,"chargeCable":null}]}]}
}
```

Read raw nullable columns directly from the frozen connection. Source NULL is
JSON null; measured zero stays zero. Do not reuse live readers that substitute
`SystemTime::now` for open-session ends or turn missing telemetry into zero.
Include only selected-car drives/charges already represented in the same
snapshot; sort by source timestamp then stable row ID. If a table/column is
missing, return typed unavailable with counts, never invented exact-empty data.

Tests must cover one frozen snapshot with post-capture live mutation, selected
car isolation, NULL versus measured zero for speed/power/SOC/odometer/elevation,
sparse/gapped timestamps, open charges without wall-clock substitution,
deterministic ordering, missing table/column unavailable state, no coordinates
outside the bundle, and old response decoding without `sessionBundle`.

Worker gate: only `lightweight_commands` are visible to implementation workers.
No xcodebuild, simulator/device build, full cargo suite, or other expensive
validation. Full acceptance runs once in the reviewed integration worktree.
