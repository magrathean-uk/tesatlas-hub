# Edge — optional native Mac ingestion

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Publication HEAD bd632c8f; exact source handoff c9965cd2. G5 proved one synthetic Debian event at older runtime source 67650cd9 with durable commit-before-ACK, deduplication and restart. It does not establish current native Mac operation.

Retained receipts:
- [g5-debian-arm64-edge-hub-acceptance-2026-09-18-r5.json](g5-debian-arm64-edge-hub-acceptance-2026-09-18-r5.json)
- [f6-current-source-handoff-2026-09-19-r1.json](f6-current-source-handoff-2026-09-19-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Build/run native ARM64 Edge and the pinned receiver/overlay from existing sources, with Hub-owned fresh config and credentials. Verify receiver-first startup, loopback ingestion separation and strict mTLS. No packaging work.

2. Bind the current Hub delivery/storage subset and prove encrypted bounded spool, stable IDs, durable projection before occurrence-bound ACK, no duplicates and correct gaps/dispositions.

3. Exercise lost ACK, conflicting identity, transaction fault, quota/backpressure, disconnect/restart and credential rotation. Verify status/doctor, spool recovery and data-preserving stop/start.

4. Keep Tesla account credentials and vehicle-command routes out of Edge. Use local emulation for dependencies; real passive data requires separate fresh authority/input.

5. Provide an exact source/config/profile handoff and one coherent functional result to the integrated Mac lane.

## Next action and completion

Prepare native ARM64 receiver/Edge config and fault cases now; run once the specific native Hub delivery/storage contract is ready, without waiting for complete F1.

Pass: Native Mac delivery is durable, deduplicated and recoverable under the agreed fault cases, with bounded spool behavior and useful diagnostics; Hub still works with Edge absent.

Current milestones: MAC-2, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (EDGE-01, EDGE-02, EDGE-03, EDGE-04, EDGE-05) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
