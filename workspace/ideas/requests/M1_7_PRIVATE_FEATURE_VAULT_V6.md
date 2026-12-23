---
title: Teslatlas M1.7 private feature vault foundation v6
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
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
lightweight_commands:
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
---

Build only the app-owned private feature vault. Keep Keychain storage
`WhenUnlockedThisDeviceOnly`, non-synchronizable, random 256-bit AES-GCM key
only, stable service/account, typed fail-closed errors, typed content enum,
AES-GCM AAD binding schema/source/vehicle/record/revision/content, fresh
nonces, atomic replacement, backup exclusion, complete file protection where
supported, protected-data gating, and no plaintext or secret logging.

Fix v5 exactly:

- compile the two source files together in every gate; the vault is allowed to
  depend on the protocol declared in `PrivateFeatureKeychain.swift`;
- call the complete Foundation API
  `replaceItem(at:withItemAt:backupItemName:options:resultingItemURL:)` with
  `backupItemName: nil`, `options: []`, and `resultingItemURL: nil` (the
  two-argument spelling is not accepted by this SDK);
- tests must create/load a key after setUp deletes it, then prove valid
  round-trip, missing-key after a valid file, independent ciphertext/nonce/AAD
  tamper, wrong scope on the same path, restart namespace, malformed key,
  duplicate add, locked state, atomic replacement, backup exclusion, and no
  secret output;
- inject a test keychain or isolated namespace. Teardown removes it. No global
  stale keychain item or duplicate raw Security constants in the vault.

Worker gate: only `lightweight_commands` are visible to implementation workers.
Do not run xcodebuild, simulator/device builds, full cargo builds/tests, or
other expensive validation. Full acceptance belongs only to integration after
Gemini review.
