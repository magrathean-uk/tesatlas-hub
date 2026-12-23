---
title: Teslatlas M1.7 private feature vault foundation v9
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: foundation
required_base_commit: a42205131d09d00a95f9f395ef9dbf554edac47e
require_clean_base: true
denied_sibling_paths:
  - hub
required_controller_commit: d3216d53dd59e3b158b221e72ffec410f374824c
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

Correct M1.7 on clean app tip `a4220513`. Prior candidate `9bfbefc6` passed
worker/Gemini/integration checks but was rejected by Sol; do not reuse it.

Build only the app-owned private feature vault. Keep Keychain storage
`WhenUnlockedThisDeviceOnly`, non-synchronizable, random 256-bit AES-GCM key
only, stable service/account, typed fail-closed errors, typed content enum,
AES-GCM AAD binding schema/source/vehicle/record/revision/content, fresh
nonces, atomic replacement, backup exclusion, complete file protection where
supported, protected-data gating, and no plaintext or secret logging.

Use one namespace-wide lock shared by every `PrivateFeatureKeychain` instance
for the complete read/conditional-add operation. Concurrent instances using
the same backend must create exactly one key and return the same key. Preserve
locked, missing, malformed, duplicate, and unavailable Keychain errors without
collapsing them.

Implement and execute real `PrivateFeatureVaultTests` covering: valid round
trip; ciphertext tamper; nonce tamper; AAD/content/scope tamper; wrong scope
must reach authentication failure rather than merely missing-file behavior;
missing file versus unreadable file classification; malformed key; locked
state; duplicate add; restart namespace; namespace-wide concurrent
load-or-create; no-secret-output; atomic replacement failure; temporary-file
cleanup after every failure; backup exclusion; complete file protection; and
teardown removal of the injected key. Use injectable keychain/file seams where
needed, but do not weaken production behavior to test it.

Use the exact Xcode-beta Foundation spelling
`replaceItemAt(_:withItemAt:backupItemName:options:)`: the first argument has
no label and there is no `resultingItemURL` argument. Ensure temporary files
are removed on both success and failure. Compile both source files together,
then run the focused Xcode test command in the single integration worktree;
source typecheck alone is insufficient.

No Hub, Rust, Features, App shell, network, or plaintext diagnostics. Worker
gate exposes only `lightweight_commands`; no xcodebuild, simulator/device
builds, or other expensive validation. Full acceptance runs only after
Gemini independent review in integration.
