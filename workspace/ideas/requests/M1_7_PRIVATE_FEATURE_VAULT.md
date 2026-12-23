---
title: Teslatlas M1.7 private feature vault foundation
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

# M1.7 private feature vault foundation

Build only the app-owned privacy seam. Do not touch Hub, Rust, app features,
navigation, exports, or existing credential `KeychainManager` behavior.

Add a narrow feature-owned key API using `WhenUnlockedThisDeviceOnly` and
non-synchronizable generic-password items. Store only random AES-GCM key bytes
in Keychain. Use a stable service/account namespace and fail closed for lock,
missing key, malformed key, duplicate, or unexpected Security.framework status.
Do not reuse the existing `KeychainManager.save` unchanged; its accessibility
class is intentionally weaker for background credentials.

Add `PrivateFeatureVault` with typed AES-GCM envelopes for future saved-place
rules, overrides, Album drafts, render revisions, notes, and imported photo
copies. Payloads live under Application Support, use atomic replace, exclude
from backup, and apply complete file protection where the platform supports it.
AAD must bind schema version, source identity, car/vehicle scope, record ID,
revision, and content type. Nonces must be unique. Plaintext, keys, labels,
coordinates, notes, ciphertext, and nonce bytes never enter logs, diagnostics,
public export, or backup preview. Decrypt only after protected-data/unlock
check and return typed errors; never silently fall back to plaintext.

Keep this card mechanical: no saved-place schema, no Album UI, and no Rust
classification. Reuse CryptoKit and existing local generated-file protection
patterns where sound. Add focused fixture tests for round-trip, tampered
ciphertext/AAD/nonce, wrong scope, missing key, lock/unavailable state,
atomic replacement, backup exclusion, and restart-safe key lookup. Tests must
not print secrets or retain plaintext fixtures after completion.
