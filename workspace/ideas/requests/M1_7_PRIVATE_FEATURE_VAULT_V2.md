---
title: Teslatlas M1.7 private feature vault foundation v2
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
  - swiftc -parse Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - swiftc -parse Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
lightweight_commands:
  - swiftc -parse Teslatlas/Core/Security/PrivateFeatureKeychain.swift
  - swiftc -parse Teslatlas/Core/Security/PrivateFeatureVault.swift
  - git diff --check
---

Build only the app-owned privacy seam. Do not touch Hub, Rust, app features,
navigation, exports, or existing credential `KeychainManager` behavior.

Fix the rejected M1.7 candidate, not just its wording. Keep the feature-owned
Keychain API: `WhenUnlockedThisDeviceOnly`, non-synchronizable generic password,
random 256-bit AES-GCM key bytes only, stable service/account, and typed
fail-closed status errors.

Keep typed AES-GCM envelopes under Application Support. AAD must bind schema
version, source identity, vehicle scope, record ID, revision, and a typed
content enum. Use fresh nonces, atomic replacement, backup exclusion, complete
file protection where supported, protected-data gating, and no plaintext
fallback or secret logging.

Required test evidence in `PrivateFeatureVaultTests.swift`:

- missing-key test must first create a valid encrypted file, then use a
  separate keychain with no key and assert the typed key-missing error;
- ciphertext tamper, nonce tamper, and AAD/scope tamper must be independent;
- wrong scope must read the same record path or otherwise prove authentication,
  not merely a different missing filename;
- restart lookup must preserve the exact service/account namespace;
- malformed key, duplicate add, locked/unavailable state, atomic replacement,
  backup exclusion, and no-secret-output checks;
- use deterministic test fixtures and clean temporary files.

Keep tests aligned with the public API. Do not claim tests ran if only parsing
ran. Worker gate: run only `lightweight_commands`; never run xcodebuild,
simulator/device builds, full cargo builds/tests, or other expensive validation.
The full build belongs only to the reviewed integration worktree.
