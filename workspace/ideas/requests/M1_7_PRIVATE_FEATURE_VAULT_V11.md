---
title: Teslatlas M1.7 private feature vault v11 SDK signature correction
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

Correction only. Prior v10 worker typecheck proved the Xcode-beta SDK signature
requires the `resultingItemURL` argument:

`replaceItem(at:withItemAt:backupItemName:options:resultingItemURL:)`

Call it with `resultingItemURL: nil` (or capture the returned URL deliberately)
and compile both production files together before commit. Do not use the
nonexistent `replaceItemAt`, and do not omit `resultingItemURL`.

Retain v10’s full app-only vault contract and tests: random 256-bit AES-GCM
Keychain key (`WhenUnlockedThisDeviceOnly`, non-synchronizable), namespace-wide
lock, typed fail-closed errors, scoped AAD, fresh nonces, protected-data gate,
complete file protection, backup exclusion, atomic replacement, temporary
cleanup on success/failure, no secret diagnostics, all tamper/scope/lifecycle/
concurrency/failure/protection/teardown tests, and real UUID interpolation.

Focused Xcode acceptance must execute the real
`TeslatlasTests/PrivateFeatureVaultTests` target with a nonzero test count.
Worker gates stay lightweight. No Hub, Rust, Features, App shell, network, or
plaintext diagnostics.
