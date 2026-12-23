# Hub — native Mac product

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Current publication HEAD b37064c4. Historical Mac API/TS/Swift journeys are accepted against older exact source. Later Debian storage, pairing-authority recovery and package/container results are useful bounded evidence, not native control-UI or current Mac ensemble acceptance.

Retained receipts:
- [active-macos-arm64-hub-typescript-g2-g4-2026-09-18-r1.json](active-macos-arm64-hub-typescript-g2-g4-2026-09-18-r1.json)
- [f1-storage-recovery-debian13-arm64-2026-09-19-r1.json](f1-storage-recovery-debian13-arm64-2026-09-19-r1.json)
- [f1-pairing-authority-backup-restore-debian13-arm64-2026-09-20-r1.json](f1-pairing-authority-backup-restore-debian13-arm64-2026-09-20-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Own the shared Mac development environment. Reconcile the running Debian guest/interrupted worker and disk limits; then start current Hub natively with owned config, scoped TLS and durable synthetic data. Use existing wrappers; no installer/package pipeline.

2. Make the existing Hub control app under hub/macos/ and CLI usable with the source-run backend. Provide explicit development connection support if installer-only assumptions block it, preserving production trust and installation checks.

3. Complete the supported API matrix: discovery/auth, current/history, opaque cursors, ETags, sync manifest/no-op, authorized pack streaming/export, errors and limits. Preserve the explicit absence of unsupported rich routes.

4. Exercise import/storage/migrations, repair/retention, local Legacy/Fleet adapter emulation and isolated data/config/TLS/credential recovery. Treat data backup and pairing-authority recovery separately.

5. Supply fresh narrow runtime handoffs to Edge, TS, Swift and HA as each API subset is ready. Own the private guest-to-host HA connection and final integrated demonstration.

## Next action and completion

Reconcile live runtime ownership and space, then establish the current source-run native Mac Hub baseline: discovery, current/history, durable restart and one operator start/stop path.

Pass: Native UI/CLI and documented supported behavior work; Edge and consumers see consistent durable data through faults and recovery. MAC-5 real-use evidence and independent review remain required.

Current milestones: MAC-0, MAC-1, MAC-2, MAC-3, MAC-4, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (HUB-01, HUB-02, HUB-03, HUB-04, HUB-05, HUB-06, HUB-07, HUB-08, HUB-09, HUB-10, HUB-11, HUB-12, HUB-13) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
