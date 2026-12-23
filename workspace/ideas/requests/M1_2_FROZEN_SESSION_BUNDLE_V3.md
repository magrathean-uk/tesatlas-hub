---
title: Teslatlas M1.2 frozen session bundle v3
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: data_foundation
required_base_commit: ACCEPTED_M1_1_INTEGRATION_SHA
require_clean_base: true
denied_sibling_paths:
  - hub
denied_sibling_drift_policy: observe
required_controller_commit: 6a1aef7
required_completed_tasks:
  - 20260811-163657-Teslatlas-M1-1-frozen-insight-receipt-v7:ACCEPTED_INTEGRATION_SHA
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
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked export_snapshot::tests::session_bundle
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorTransport.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource.swift
  - swiftc -parse Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift
  - swiftc -parse TeslatlasTests/LocalIntelligenceSnapshotTests.swift
  - git diff --check
required_output:
  - changed files
  - nonzero focused test counts and exit codes
  - one-snapshot mutation and scope evidence
  - nullable/zero/open-session evidence
  - scope proof and residual risks
---

Dispatch only after M1.1 v7 (or a later corrected receipt) has an accepted
Gemini review, Sol final approval, integration SHA, and a clean app cherry-pick.
Replace `ACCEPTED_M1_1_INTEGRATION_SHA` placeholders with the actual receipt
before submission. Do not reuse M1.2 v2 unchanged: it omitted charge
coordinates and session metadata needed by Habits, Explorer, and Albums.

Extend the Rust-owned online SQLite export with an optional versioned
`sessionBundle` for Deep Session Explorer, Conditions Explorer, Metric Replay,
saved-place matching, and Journey Albums. The bundle and `insightReceipt` must
come from one sealed SQLite backup. Never issue a second live read. Preserve
old requests/responses when the bundle is absent. Add an explicit Swift
`includeSessionBundle` request flag; missing or false means no bundle. Swift
does no SQL, grouping, confidence calculation, or NULL-to-zero mapping.

Contract `m1.2`:

```json
{
  "contractVersion": "m1.2",
  "scope": {"carId": 0, "sourceIdentity": "receipt value only"},
  "driveSessions": {
    "availability": "exact|partial|unavailable",
    "eligibleDriveCount": 0,
    "includedDriveCount": 0,
    "drives": [{
      "driveId": 0, "startMs": 0, "endMs": null, "isOpen": false,
      "distanceKm": null, "energyAddedKWh": null,
      "positions": [{
        "id": 0, "dateMs": 0, "latitude": 0, "longitude": 0,
        "speed": null, "power": null, "batteryLevel": null,
        "elevation": null, "odometer": null,
        "insideTemp": null, "outsideTemp": null,
        "presence": {"speed": "measured|missing", "power": "measured|missing",
          "batteryLevel": "measured|missing", "elevation": "measured|missing",
          "odometer": "measured|missing"}
      }]
    }]
  },
  "chargeSessions": {
    "availability": "exact|partial|unavailable",
    "eligibleChargeCount": 0,
    "includedChargeCount": 0,
    "charges": [{
      "chargeId": 0, "startMs": 0, "endMs": null, "isOpen": false,
      "durationSeconds": null, "energyAddedKWh": null,
      "startLatitude": null, "startLongitude": null,
      "chargeType": null, "costSlices": [],
      "samples": [{
        "id": 0, "timestampMs": 0, "batteryLevel": null,
        "usableBatteryLevel": null, "chargeEnergyAddedKWh": null,
        "chargerPowerKw": null, "chargerVoltage": null,
        "chargerActualCurrent": null, "chargerPilotCurrent": null,
        "chargerPhases": null, "outsideTempC": null,
        "batteryHeaterOn": null, "fastChargerPresent": null,
        "fastChargerBrand": null, "fastChargerType": null,
        "chargeCable": null
      }]
    }]
  }
}
```

Use the current schema's exact nullable columns and existing Rust cost/type
provenance; do not invent columns or convert currencies. Charge coordinates
are private snapshot inputs for saved-place matching only. They must never
appear in diagnostics, default Rewind, redacted Album/share DTOs, logs, or
public exports. `sourceIdentity` is the receipt's opaque scope value, not a
VIN or raw vehicle identity.

Read nullable columns directly from the frozen connection. Source NULL is JSON
null with an explicit presence/missing state; measured zero stays zero. Open
sessions have `endMs: null` and no wall-clock substitution. Keep invalid or
missing duration/energy/type/cost as unavailable with counts/reasons. If a
table or column is missing, return typed unavailable, never invented exact
empty data. Include selected-car session metadata, route positions, charge
start coordinates, and sample rows in deterministic source-timestamp/row-ID
order. Reject cross-car data.

Tests must execute at least one test for every focused command and cover:

- one frozen snapshot with a post-capture live mutation or live-file rename;
- proof the bundle and receipt use the same snapshot and no second live read;
- selected-car isolation and source-scope propagation;
- NULL versus measured zero for speed, power, SOC, odometer, elevation, and
  charge fields;
- sparse/gapped timestamps and deterministic ordering;
- open drives/charges without current-time substitution;
- charge coordinates present/missing, including no plaintext leakage outside
  the private bundle;
- missing table/column typed-unavailable state;
- old response decoding with `sessionBundle` absent, not merely JSON null.

Worker gate exposes only `lightweight_commands`. No xcodebuild,
simulator/device builds, full cargo suite, or other expensive validation.
Full acceptance runs once in the reviewed integration worktree.
