---
title: Teslatlas M1.7 private feature vault foundation v8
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

Fix v7 with the exact Xcode-beta Foundation spelling. Swift bridges this API as
`FileManager.default.replaceItemAt(_:withItemAt:backupItemName:options:)`:
the first argument has no label, and there is no `resultingItemURL` argument.
Use `replaceItemAt(url, withItemAt: temporary, backupItemName: nil, options: [])`
and ignore/retain its returned URL. Do not use `replaceItem(at:)`.

Keep `loadOrCreateKey()` atomic under one lock, including the read and
conditional add; concurrent callers must never create two keys or fail with a
duplicate. Compile both source files together. Tests create/load a key after
setUp deletes it, then cover valid round-trip, missing-key with valid file,
independent ciphertext/nonce/AAD tamper, wrong scope, restart namespace,
malformed key, duplicate add, locked state, atomic replacement, backup
exclusion, concurrent load-or-create, and no secret output. Inject a test
keychain or isolated namespace; teardown removes it.

Worker gate: only lightweight commands are visible to implementation workers.
No xcodebuild, simulator/device builds, full cargo builds/tests, or other
expensive validation. Full acceptance belongs only to integration after review.
