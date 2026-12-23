---
title: Teslatlas M1.2 frozen session bundle
task_class: teslatlas_luna_max
candidate_count: 1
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
---

# M1.2 frozen session bundle

Base must be the accepted M1.1 app tip on `feature/app-local-intelligence`.

Extend the existing Rust-owned online SQLite export snapshot with an optional
`sessionBundle` used by Deep Session Explorer, Conditions Explorer, Metric
Replay, and Journey Albums. It must be produced from the same sealed SQLite
backup as `snapshotId`, drives, charges, availability, and `insightReceipt`.
Never issue a second live read. Preserve old requests and responses when the
bundle is absent.

The Swift export request gains an explicit `includeSessionBundle` flag and the
existing capture path sets it only for local-intelligence consumers. Rust
accepts missing/false as no bundle. Bundle identity is selected-car scoped and
contains only source IDs already present in the frozen copy; never VIN,
credentials, labels, addresses, geofences, or notes.

Bundle shape, version `m1.2`:

```json
{
  "contractVersion": "m1.2",
  "drivePositions": {
    "availability": "exact|partial|unavailable",
    "eligibleDriveCount": 0,
    "includedPositionCount": 0,
    "drives": [{"driveId": 0, "positions": [{
      "id": 0, "dateMs": 0, "latitude": 0, "longitude": 0,
      "speed": null, "power": null, "batteryLevel": null,
      "elevation": null, "odometer": null, "insideTemp": null,
      "outsideTemp": null,
      "presence": {"speed": "measured|missing", "power": "measured|missing",
                   "batteryLevel": "measured|missing", "elevation": "measured|missing",
                   "odometer": "measured|missing"}
    }]}]
  },
  "chargeSamples": {
    "availability": "exact|partial|unavailable",
    "eligibleChargeCount": 0,
    "includedSampleCount": 0,
    "charges": [{"chargeId": 0, "samples": [{
      "id": 0, "timestampMs": 0, "batteryLevel": null,
      "usableBatteryLevel": null, "chargeEnergyAddedKWh": null,
      "chargerPowerKw": null, "chargerVoltage": null,
      "chargerActualCurrent": null, "chargerPilotCurrent": null,
      "chargerPhases": null, "idealRangeKm": null, "ratedRangeKm": null,
      "outsideTempC": null, "batteryHeaterOn": null,
      "batteryHeater": null, "batteryHeaterNoPower": null,
      "notEnoughPowerToHeat": null, "fastChargerPresent": null,
      "fastChargerBrand": null, "fastChargerType": null, "chargeCable": null
    }]}]
  }
}
```

Rust reads raw nullable columns directly from the frozen connection. A source
NULL stays JSON null; measured zero stays zero. Do not reuse a live read that
fills open-session end times from `SystemTime::now`, or a reader that turns
NULL distance/telemetry into zero. Include positions/samples only for selected
car drives/charges represented in the same snapshot and order by source
timestamp, then stable row ID. If a table/column is unavailable, return the
typed unavailable state with counts, not an invented empty exact result.

Swift adds typed `SessionBundle` DTO/domain values and carries them unchanged
into `ExportSnapshot`. It performs no SQL, confidence calculation, grouping,
or null-to-zero conversion. Existing `Position`/`ChargeSample` types may be
reused only where their optional fields preserve the raw fact; otherwise use a
new snapshot-only type. Do not change feature UI in this card.

Tests must cover: one frozen snapshot with live mutation after capture;
selected-car isolation; NULL versus measured zero for speed/power/SOC/
odometer/elevation; sparse/gapped timestamps; open charge without wall-clock
substitution; deterministic ordering; missing table/column unavailable state;
and old response decoding without `sessionBundle`. Run only the listed
acceptance commands. No Hub changes.
