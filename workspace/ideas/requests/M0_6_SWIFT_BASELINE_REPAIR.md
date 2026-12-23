---
title: Teslatlas M0.6 Swift baseline repair
task_class: teslatlas_luna_max
candidate_count: 1
owned_paths:
  - Teslatlas/Features/Settings/SettingsViewModel.swift
forbidden_paths:
  - Hub/**
  - teslatlas-core/**
  - Teslatlas/Core/**
  - Teslatlas/Features/**
  - Teslatlas/Networking/**
  - Teslatlas/App/**
acceptance_commands:
  - bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/LocalIntelligenceSnapshotTests
  - bash Scripts/run-lightweight-tests.sh
  - git diff --check
required_output:
  - changed files
  - exact compiler/test commands and exit codes
  - scope proof
  - remaining risks
---

# M0.6 Swift baseline repair

Base is the clean app branch checkpoint `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`.

Make only the smallest syntactic repair required for the existing focused Swift
test to compile. Current evidence shows `SettingsViewModel` reaches the end of
its class without the closing brace before `extension SettingsViewModel` near
line 1161. Add that one missing class closure. Do not change behavior, product
features, Rust, networking, Hub, formatting outside the owned file, or tests
unless the compiler proves one is required.

Work only in the scheduler-created app worktree. Commit the bounded change.
Return a concise evidence receipt. If the compiler shows a different cause,
stop and report it instead of broadening scope.
