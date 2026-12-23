# Swift — four public libraries on current macOS

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Publication HEAD 8c254d78. Historical external Hub consumption passed on macOS 27; the later Linux ARM64 Swift 6.0.3 slice compiled/executed all four libraries but did not prove live Hub semantics. Catalog/source provenance work is retained.

Retained receipts:
- [g6-macos-arm64-external-consumer-acceptance-2026-09-19-r2.json](g6-macos-arm64-external-consumer-acceptance-2026-09-19-r2.json)
- [f3-native-linux-arm64-platform-gate-2026-09-20-r1.json](f3-native-linux-arm64-platform-gate-2026-09-20-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Build all four public libraries and run external consumers on the current Mac using SDK-owned tools only.

2. Keep TeslatlasHubSDK/TeslatlasCommands bound to rich Protocol, TeslatlasHubV1Compatibility to its separate deployed-Hub contract, and TeslatlasCurrentHub to hub-http-v1@1.0.0. Do not share routes/models/capabilities implicitly.

3. Exercise CurrentHub discovery/trust, pairing/replay, auth/rotation/revocation, current/history/cursors/ETags, typed errors and outage/restart against native Mac Hub.

4. Exercise rich/compatibility libraries against their own deterministic contract/reference fixtures. No invented current-Hub routes or real vehicle commands.

5. Verify semantics alongside TS/HA using the same integrated dataset and maintain a minimal usable external example. macOS14/iOS17/Linux-floor work is deferred.

## Next action and completion

Prepare/run current-host public-library and reference checks; consume the native Hub auth/read handoff as soon as it is ready. Do not wait for unavailable older OS runtimes.

Pass: All four libraries work on the actual current Mac within their distinct contracts, and the live CurrentHub consumer recovers correctly and agrees with the shared dataset.

Current milestones: MAC-3, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (SWIFT-01, SWIFT-02, SWIFT-03) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
