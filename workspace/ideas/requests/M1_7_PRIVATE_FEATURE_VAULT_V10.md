---
title: Teslatlas M1.7 private feature vault v10 API correction
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation-correction
required_base_commit: a42205131d09d00a95f9f395ef9dbf554edac47e
require_clean_base: true
denied_sibling_paths:
  - hub
required_controller_commit: 32f908ecec44fe38386214e01c7f3dea15ce2e26
required_completed_tasks:
  - 20260811-061706-Teslatlas-M0-6-Swift-baseline-repair--pa:d0b5b93fcc34e8e95d4dccbc4562ded924e743ed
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
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/PrivateFeatureVaultTests
  - git diff --check
lightweight_commands:
  - swiftc -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift Teslatlas/Core/Security/PrivateFeatureVault.swift
  - swiftc -parse TeslatlasTests/PrivateFeatureVaultTests.swift
  - git diff --check
required_output:
  - changed files
  - real vault test count and exit code
  - keychain/file protection and tamper evidence
  - scope proof and residual risks
---

Correction only. Prior candidate `44046533a899377e22437f6037d0cefc399501bb`
was rejected because it calls a nonexistent `FileManager.replaceItemAt`.
Use the Foundation API exactly as declared on Xcode-beta:
`replaceItem(at:withItemAt:backupItemName:options:)`. Compile both production
files together before commit; source typecheck is not enough for acceptance.

Retain the app-only vault contract: a random 256-bit AES-GCM key in
`WhenUnlockedThisDeviceOnly` non-synchronizable Keychain storage; namespace-wide
lock across all instances; typed locked/missing/malformed/duplicate/unavailable
errors; AAD bound to schema/source/vehicle/record/revision/content; fresh
nonces; protected-data gating; complete file protection and backup exclusion;
atomic replacement; temporary cleanup on success and every failure; no secret
diagnostics. Preserve the full tamper, nonce, AAD/content/scope, wrong-scope,
missing/unreadable/malformed, locked, duplicate, restart, concurrent
load-or-create, no-secret, atomic-failure, cleanup, protection, and teardown
tests. Fix the test fixture UUID strings to use real interpolation.

The focused Xcode command above must execute the real
`TeslatlasTests/PrivateFeatureVaultTests` target and report a nonzero test
count. No Hub, Rust, Features, App shell, network, or plaintext diagnostics.
Worker gates stay lightweight; full Xcode runs only in the reviewed integration
worktree.
