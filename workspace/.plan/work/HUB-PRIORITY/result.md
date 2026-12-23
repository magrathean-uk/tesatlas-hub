## RESULT HUB-PRIORITY
status: blocked
summary: Outcome 1 committed (f1cb4859): both plists set ProcessType Standard, and the existing drift check rewrites a Background plist on app start and reinstall; tests updated plus a new rewrite test.
Outcome 2 blocked: macOS thread QoS needs a C call; src/lib.rs:3 forbids unsafe and no current dependency has a safe wrapper; needs Cargo.toml:95 and Cargo.lock (new dependency) or a helper crate.
Without outcome 2 the hand-back publication runs at normal priority on G's Mac. App build not run: no lane slot (load 42 above 24, both slots held); run killed.
App test class for the lead: HubLaunchAgentTests (new: testBackgroundProcessTypePlistIsRewrittenAsStandard). Details: .plan/work/HUB-PRIORITY/notes.md; build script: .plan/work/HUB-PRIORITY/appbuild.sh.
changes: macos/TesatlasHubApp/TesatlasHubApp/HubLaunchAgent.swift, macos/TesatlasHubApp/TesatlasHubApp/DevelopmentHubRuntime.swift, macos/TesatlasHubApp/TesatlasHubAppTests/HubLaunchAgentTests.swift
verification: layout, provenance, own-code and name-policy --strict gates pass (name-policy failed once, then passed on two reruns); not run, no slot: app xcodebuild build-for-testing; not run, blocked or left to the lead: Rust check, clippy, handback test and HubLaunchAgentTests
risks: until outcome 2 lands, the hand-back publication bursts run at normal priority and may slow G's foreground work; the app target is not build-verified
questions_for_g: none
