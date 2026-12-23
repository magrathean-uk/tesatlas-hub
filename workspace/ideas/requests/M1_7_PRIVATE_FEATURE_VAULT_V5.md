---
title: Teslatlas M1.7 private feature vault foundation v5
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

Fix every rejected-v4 defect:

- call the real Swift API `FileManager.replaceItem(at:withItemAt:)`;
- make `PrivateFeatureVault` depend on the feature-owned
  `PrivateFeatureKeychain` protocol/API, never duplicate raw Security load
  logic or service/account constants;
- tests must create/load a key after setUp deletes it, then prove valid
  round-trip, missing-key after a valid file, independent ciphertext/nonce/AAD
  tamper, wrong scope on the same path, restart namespace, malformed key,
  duplicate add, locked state, atomic replacement, backup exclusion, and no
  secret output;
- inject a test keychain or isolated namespace. Teardown removes it. Tests
  must typecheck the vault with its feature-owned keychain dependency together,
  or otherwise provide the declared protocol in the compile command.

Worker gate: run only `lightweight_commands`; the acceptance list is withheld
from implementation workers. Do not run xcodebuild, simulator/device builds,
full cargo builds/tests, or other expensive validation. Full acceptance belongs
only to the reviewed integration worktree.
