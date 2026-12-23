---
title: Teslatlas M1.7 private feature vault v12 target-SDK proof
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation-correction
required_base_commit: b67e1d1e236fe8e57658c167eac64369e8e23426
require_clean_base: false
denied_sibling_paths:
  - hub
denied_sibling_drift_policy: observe
required_controller_commit: 22711ef467a45add419bbcac98f213164ac393cd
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
  - swiftc -sdk /Applications/Xcode-beta.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS27.0.sdk -target arm64-apple-ios27.0 -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift Teslatlas/Core/Security/PrivateFeatureVault.swift
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/PrivateFeatureVaultTests
  - git diff --check
lightweight_commands:
  - swiftc -sdk /Applications/Xcode-beta.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS27.0.sdk -target arm64-apple-ios27.0 -typecheck Teslatlas/Core/Security/PrivateFeatureKeychain.swift Teslatlas/Core/Security/PrivateFeatureVault.swift
  - swiftc -parse TeslatlasTests/PrivateFeatureVaultTests.swift
  - git diff --check
required_output:
  - changed files
  - target-SDK compile result and real vault test count/exit code
  - keychain/file protection and tamper evidence
  - scope proof and residual risks
---

Correction only. v11’s worker typecheck passed the iOS 27 SDK call
`replaceItem(at:withItemAt:backupItemName:options:resultingItemURL:)`, but a
Gemini review incorrectly applied a different macOS signature and rejected it.
Use the direct iOS 27 SDK command above as the authority. Do not switch to
`replaceItemAt` unless the target-SDK compiler proves it; the app build target
is iOS 27.

Retain the full v11 app-only vault contract: random 256-bit AES-GCM key in
`WhenUnlockedThisDeviceOnly` non-synchronizable Keychain storage, namespace-wide
lock, typed fail-closed errors, scoped AAD, fresh nonces, protected-data gate,
complete file protection, backup exclusion, atomic replacement, temporary
cleanup on every path, no secret diagnostics, complete tamper/scope/lifecycle/
concurrency/failure/protection/teardown tests, and real UUID interpolation.

Worker runs only the two lightweight checks above. Full focused XCTest runs in
the reviewed integration worktree. No Hub, Rust, Features, App shell, network,
or plaintext diagnostics.
