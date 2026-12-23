---
title: Teslatlas M0.6 Swift baseline repair (fast syntax gate)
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
  - swiftc -parse Teslatlas/Features/Settings/SettingsViewModel.swift
  - bash Scripts/run-lightweight-tests.sh
  - git diff --check
---

# M0.6 fast syntax gate

Base is the current clean app checkpoint `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`.

Add exactly the missing class-closing brace before `extension SettingsViewModel` in the owned file. Do not change behavior, Rust, networking, Hub, tests, or unrelated files. Commit the bounded change.

This card uses a local Swift parse gate plus the repository lightweight gate. Full simulator/Xcode validation remains a separate later gate; do not claim it here.
