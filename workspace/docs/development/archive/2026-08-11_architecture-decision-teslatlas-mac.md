# Teslatlas Mac architecture decision

> **Frozen decision, not production proof.** No real credential, Tesla request, wake, install, or collection occurred.

## Decision

Choose the **minimal single runtime**.

One signed, launchd-managed `teslatlas-hub` process will own:

- HTTP serving and one-time pairing;
- selected-car collection;
- legacy `ownerapi` refresh state;
- durable access-plus-refresh pair;
- signed pack generation and incremental lineage;
- Keychain access through a narrow local helper or equivalent in-process adapter.

The helper may be invoked over protected stdin/pipe. It is not a persistent process and never becomes a second refresh authority.

Freeze the split manager/server/collector/broker/XPC path as unused reference. Preserve its dirty files. Do not build, install, activate, or delete them in this phase. Future production wiring removes the separate `collect-supervised` launchd job; collection starts inside the serving runtime.

Reopen this decision only if focused evidence proves the single process cannot protect tokens, remain sole refresh authority, or meet pinned TeslaMate parity.

## Comparison

| Measure | Minimal single runtime | Split Swift/XPC runtime |
| --- | --- | --- |
| Working code retained | Rust server, collector, storage, signed packs, pairing, launchd wrapper, Keychain helper | Same Rust core plus unconnected Swift manager, service accounts, XPC contracts, broker/state/key scaffolding |
| Missing production wiring | Join `serve` and supervised collection; connect durable Keychain pair and refresh runtime; install one job | Build/sign/embed three service binaries; wire Rust XPC client, broker backend, authority state, credential handoff, installer activation |
| Refresh boundary | One long-lived signed process | Broker plus collector authority protocol |
| Install burden | One launchd job; one runtime identity | Multiple LaunchDaemons, accounts, Mach services, ACLs, update and uninstall order |
| Real-Mac proof | launchd, Keychain, restart, crash, rotation, no-wake, rollback | Minimal proof plus XPC peer identity, UID isolation, broker lifetime, ACL and atomic handoff |
| Estimated slices to first end-to-end | 4 | 8–10 |
| Verdict | **SELECTED** | REJECTED: extra unproved wiring without required product gain |

Slice counts are planning estimates from the bounded Luna map, not delivery claims.

## Mandatory invariants

1. Exactly one refresh authority exists before, during, and after cutover.
2. Access and refresh values persist as one durable pair.
3. No Tesla token enters argv, environment, ordinary files, logs, diagnostics, pairing, or app protocol.
4. The iOS app receives only Hub profile/bearer material, never Tesla credentials.
5. Collection is read-only and never wakes or commands the vehicle.
6. Startup/retry/redirect/save/crash behavior meets or exceeds the pinned reference.
7. Rollback uses the latest durable pair and never starts two collectors.
8. Split-path files remain inert unless this decision is reopened by failing evidence.

## Known implementation risks

- Combining network service and token authority removes the split design's process boundary. The runtime must retain strict request parsing, least privilege, and a fixed no-network Keychain adapter surface.
- The packaged Keychain helper is not yet a durable token-pair backend; current evidence is cursor-oriented and login-user scoped.
- The existing LaunchAgent-style path does not prove operation across logout.
- No combined server/collector lifecycle exists yet. Their failure and shutdown behavior must become one supervised lifecycle.

## Evidence → Finding → Path

### Evidence

- E-006: `hub/Cargo.toml:13` defines one Rust binary.
- E-007: `hub/src/main.rs:634` and `hub/src/main.rs:639` dispatch serving and supervised collection as separate commands in that binary.
- E-008: `hub/src/collector.rs:1149` hard-disables the macOS brokered lease path.
- E-009: `hub/packaging/com.teslatlas.hub.plist.in:7` starts only `serve`; `hub/packaging/com.teslatlas.hub.supervised.plist.in:7` starts a second `collect-supervised` job.
- E-010: `hub/scripts/build-mac-artifact.sh:259` builds one Rust binary and one Keychain helper, then packages only the legacy two-job plist templates.
- E-011: `hub/packaging/macos/teslatlas-credential-broker.swift:22` deliberately returns `backendUnavailable`.
- E-012: `hub/packaging/macos/teslatlas-service-manager.swift:5` names broker/server/collector services, but the candidate build script does not compile or install them.
- E-013: Luna task `20260811-091902-Teslatlas-Mac-architecture-readonly-cf7904` completed through subscription-only `gpt-5.6-luna`; no source writes occurred.
- E-014: Independent Sol architecture review passed the decision and confirmed the dirty-tree ownership gate; no source writes or tests occurred.

### Findings

- F-005: The current deliverable already centers on one Rust executable, but it is not one working runtime because serving and collection are launched separately.
- F-006: The split path is safety scaffolding, not production wiring; its broker and collector authority are intentionally unavailable.
- F-007: A single process is the shortest parity-compliant path and the clearest sole-authority boundary.

### Path

1. Freeze the exact Phase 1 denominator in `docs/2026-08-11_phase1-denominator.json`.
2. Complete the 22-scenario hermetic comparator before production credential wiring.
3. Bind the 169-field source inventory, 140-column app projection, and 17 Hub/app control chains.
4. Join server and collector lifecycle in one runtime.
5. Wire protected durable Keychain pair, install one launchd job, then run containment gates.

## Current gate

Architecture: **PASS**. Phase 1 denominator: frozen. Production readiness: **NOT PROVED**. Real credential admission: **FORBIDDEN**.
