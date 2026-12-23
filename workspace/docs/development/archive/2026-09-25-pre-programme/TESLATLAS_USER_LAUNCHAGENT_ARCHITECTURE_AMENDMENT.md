# Teslatlas Mac runtime amendment: user LaunchAgent and Data Protection Keychain

Status: owner-approved architecture amendment  
Date: 2026-08-13  
Target user: `owner`, UID `501`

## Authority

This document records the owner's current product decision. It supersedes only the conflicting Mac lifetime and credential-custody clauses in:

- the original TeslaMate-replacement objective, SHA-256 `6e22170e44431b75dbc41ce13cc5bd72eace3c96775ec66de5e3b279056d4c77`;
- the architecture gate, SHA-256 `cd145538981d457462654cba605a356c429b14c5867ff1390fa6de1e3337e89d`;
- the earlier bounded Grok continuation goal.

All non-conflicting safety, parity, selected-car, read-only, no-wake, no-command, import, rollback, offline-App, proof, and acceptance requirements remain in force.

## Decision

Teslatlas Hub is a professional per-user Mac service:

- one signed, persistent Rust Hub process runs as `com.teslatlas.hub` in the nominated user's `gui/501` launchd domain;
- its plist is installed under that user's `~/Library/LaunchAgents`;
- it starts after that user logs in, restarts within the user session, and starts after reboot only after login;
- it does not require root, a System LaunchDaemon, service accounts, XPC credential brokerage, or the System Keychain;
- it is the sole refresh authority and the sole owner of the selected-car store;
- a native lifetime lock must be acquired before Keychain access, collection, or network use, so a duplicate process fails closed;
- the iOS/macOS App remains a Hub client and never receives or reads the Tesla owner token.

The legacy Tesla owner credential is stored in the nominated user's login-session Data Protection Keychain as a non-synchronizable generic-password item. This means the modern per-user SecItem store selected with `kSecUseDataProtectionKeychain = true`, not the legacy `login.keychain-db` file:

- service: `com.teslatlas.hub.legacy-ownerapi-state.v1`;
- account: `runtime`;
- `kSecAttrSynchronizable = false` and `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`;
- no iCloud synchronization, argv, environment, log, SQLite, plist, receipt, or plaintext-file fallback;
- routine runtime access must prohibit authentication UI and fail closed if the per-user Data Protection Keychain is locked or unavailable;
- initial provisioning may prompt once, but only in a later human-supervised real-Mac session.

The existing bounded Keychain transport work may be retained. The process model is:

- exactly one persistent Hub process and one refresh authority;
- optionally, one synchronous signed Swift Keychain helper invoked only for bounded load/compare-and-swap operations;
- the helper has no network access, timers, scheduler, durable state, refresh logic, collection authority, or independent lifetime;
- the helper exits after each request and does not weaken the one-authority rule.

A direct safe Rust Security.framework wrapper may replace the helper later only if it is already locked/offline-compatible, keeps unsafe code isolated from the `#![forbid(unsafe_code)]` crate, and has equal or stronger tests. Do not discard the working transport merely for architectural fashion.

## Lifecycle contract

- Logout: Hub is absent and performs no refresh or collection. Credential and SQLite state remain preserved. The App shows its last verified cached/offline state.
- Relogin: after the nominated user logs in and the Data Protection Keychain is available, launchd starts Hub and normal bounded reconciliation resumes.
- Reboot: no pre-login collection is required. Acceptance begins after the nominated user's next login.
- Screen lock, sleep/wake, network loss/reconnect, process restart, upgrade, and duplicate-start behavior remain separate required proofs.
- Fast user switching and other local accounts fail closed: this installation is for the nominated UID only.
- Pre-login and post-logout collection are explicitly not product requirements.

## Proof boundary

Static checks, compilation, fake Keychain tests, fake launchctl tests, and hermetic lifecycle tests are not proof of installed Data Protection Keychain behavior. Real Keychain provisioning, signed LaunchAgent installation, logout/relogin, reboot, sleep/wake, live Tesla read-only collection, and physical-iPhone acceptance remain later human-supervised sessions.

Until those sessions and independent review/integration pass, product acceptance remains `0/5`.
