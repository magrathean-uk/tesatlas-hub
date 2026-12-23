---
title: Teslatlas M1.7 private feature vault foundation v3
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

Build the app-owned private feature vault only. Do not touch Hub, Rust, app
features, navigation, exports, or existing credential `KeychainManager`.

Repair the rejected M1.7 v2 candidate. Keep `WhenUnlockedThisDeviceOnly`,
non-synchronizable generic-password storage of only a random 256-bit AES-GCM
key, stable service/account, typed fail-closed errors, typed content enum,
AES-GCM AAD binding schema/source/vehicle/record/revision/content, fresh
nonces, atomic replacement, backup exclusion, complete file protection where
supported, protected-data gating, and no plaintext or secret logging.

Known compile defect to eliminate: URL is a value type and
`URL.setResourceValues` is mutating; never call it on an immutable function
parameter. Use a mutable local URL and typecheck both source files.

Tests must prove: valid round trip; missing key after a valid encrypted file;
independent ciphertext, nonce, and AAD/scope tamper; wrong scope against the
same record path; exact service/account restart lookup; malformed key,
duplicate add, lock/unavailable state, atomic replacement, backup exclusion,
and no-secret output. Keep fixture namespaces isolated and cleanup temporary
files. Do not claim tests ran if only typechecking ran.

Worker gate: run only `lightweight_commands`; never run xcodebuild, simulator or
device builds, full cargo builds/tests, or other expensive validation. Full
acceptance runs only in the reviewed integration worktree.
