# Protocol — Mac integration contracts

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Publication HEAD c8a3ffab; accepted implementation source 53b5c648. Native/ARM64 checker and locked online seed followed by cache-backed offline reinstall passed. PRO-02 preparation in the interrupted coordinator has no accepted result.

Retained receipts:
- [f3-f6-linux-arm64-docker-checker-2026-09-19-r2.json](f3-f6-linux-arm64-docker-checker-2026-09-19-r2.json)
- [f3-f6-pro04-current-source-cold-cache-offline-reinstall-2026-09-20-r1.json](f3-f6-pro04-current-source-cold-cache-offline-reinstall-2026-09-20-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Keep rich Protocol 1.0.0–1.2.0, hub-http-v1@1.0.0 and edge-delivery-v2@2.0.0 separate. Current-Hub profile SHA-256 remains b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926 unless an intentional reviewed contract change is required.

2. Prepare the existing deterministic rich-profile reference/conformance harness independently. Check schemas/OpenAPI/events/examples and public SDK behavior without inventing rich Hub routes.

3. Against native Mac Hub, verify exact advertised discovery/auth/read/history/cursor/ETag/error behavior. Use the bounded remote-wire checker as one check, not complete lifecycle or pairing proof.

4. Verify Edge pull/ACK/gap/disposition semantics with its actual native integration. Resolve concrete contract conflicts across all affected artifacts and consumers.

5. Supply exact profile/readback evidence for the integrated data journey; validate real-data semantics only with fresh authorized input.

## Next action and completion

Prepare current-Hub and rich-profile checks independently, then run the current-Hub subset against the new native Mac Hub handoff; leave the interrupted Debian package probe unaccepted.

Pass: Every active public contract has coherent source-neutral artifacts and its appropriate conformance result; actual Mac Hub/Edge behavior matches the profiles they advertise.

Current milestones: MAC-2, MAC-3, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (PRO-01, PRO-02, PRO-03, PRO-04) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
