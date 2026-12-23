---
title: Teslatlas M1.7 private feature vault foundation v4
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation
owned_paths:
  - Teslatlas/Core/Security/PrivateFeatureVault.swift
  - Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - TeslatlasTests/PrivateFeatureVaultTests.swift
forbidden_paths:
  - Hub/**
  - teslatlas-core/**
  - Teslatlas/Features/**
  - Teslatlas/App/**
acceptance_commands:
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
lightweight_commands:
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
---

Build only the app-owned private feature vault. Keep Keychain storage
`WhenUnlockedThisDeviceOnly`, non-synchronizable, random 256-bit AES-GCM key
only, stable service/account, typed fail-closed errors, typed content enum,
AES-GCM AAD binding schema/source/vehicle/record/revision/content, fresh
nonces, atomic replacement, backup exclusion, complete file protection where
supported, protected-data gating, and no plaintext or secret logging.

Fix these rejected-v3 defects:

- use the actual Swift API `FileManager.replaceItem(at:withItemAt:)`, not
  `replaceItemAt`;
- `PrivateFeatureVault` must depend on the feature-owned
  `PrivateFeatureKeychain` protocol/API, not duplicate raw Security.framework
  load logic or service/account constants;
- tests must create/load a key after setUp deletes it, then prove valid
  round-trip, missing-key after a valid file, independent ciphertext/nonce/AAD
  tamper, wrong scope on same path, restart namespace, malformed key,
  duplicate add, locked state, atomic replacement, backup exclusion, and no
  secret output;
- inject a test keychain or use isolated namespace so tests never depend on a
  stale global keychain item. Teardown must remove it.

Typecheck both source files. Worker gate: run only `lightweight_commands`; do
not run xcodebuild, simulator/device builds, full cargo builds/tests, or other
expensive validation. Full acceptance belongs only to integration.
