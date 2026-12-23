---
title: Teslatlas M4A encrypted saved-place persistence and matcher
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: intelligence-rust
owned_paths:
  - teslatlas-core/src/db/mod.rs
  - teslatlas-core/src/db/local_intelligence/mod.rs
  - teslatlas-core/src/db/local_intelligence/saved_places.rs
  - teslatlas-core/src/db/schema/current_schema_base.rs
  - teslatlas-core/src/db/sync.rs
  - Teslatlas/Core/Security/PrivateFeatureVault.swift
  - Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - TeslatlasTests/SavedPlaceMatcherTests.swift
forbidden_paths:
  - Hub/**
  - Teslatlas/App/**
  - Teslatlas/Features/**
  - Teslatlas/Networking/TeslatlasHub*
---

Dispatch only after accepted M1.2 snapshot coordinates and M1.7 vault. Build
source/car-scoped local-owned saved places, not Hub state. Cap active rules at
five per `(sourceIdentity, carId)` in one transaction. Kinds are home, work,
school, custom; home/work/school max one each; radius is finite integer 25…5000
m inclusive. Store opaque encrypted label/centre envelopes; Keychain stores only
the feature AES key with `WhenUnlockedThisDeviceOnly`. AAD binds schema, table,
record, source, car, revision. No plaintext centre/label in logs, diagnostics,
exports, backups, or FFI responses.

Add encrypted per-charge overrides keyed by
`(sourceIdentity, carId, chargeId, chargeStartMs)` and bound to the sorted
candidate-set hash, position hash, revision, and selected place/unclassified
action. A changed rule/position makes an override stale; never retarget it.

Implement a pure Rust resolver over recorded charge coordinates from the frozen
snapshot: inclusive Haversine radius; missing/invalid point is
`unclassifiedMissingPosition`; one match is automatic; multiple matches are
`overlap` and excluded from place totals until a current override chooses one;
no nearest heuristic. Never mutate imported charge rows.

Add migration/rebuild/source-switch tests: sixth add rejected atomically,
source/car isolation, boundary radii, dateline/high-latitude distance,
overlap/override/stale override, deletion removing derived assignment only,
restart/rebuild preservation for matching scope, and zero sensitive leakage.
No Hub, network, reverse geocoding, or label in aggregate output.

Worker gate: only lightweight targeted Rust/Swift checks before review. Full
acceptance belongs to one reviewed integration worktree.
