# TypeScript — native Node and real browser

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Publication HEAD 983e8c4b. Node TLS/leaf-pin source boundary is accepted. Candidate source 56a07dd7 produced archive 070906b5e3ead04a32223ca996d88ebf6f22be252821e56ef1839da3a13e23d7; later native Linux Docker proof is package-only. Historical Mac browser acceptance is not a current integrated run.

Retained receipts:
- [f3-f6-candidate-package-2026-09-19-r1.json](f3-f6-candidate-package-2026-09-19-r1.json)
- [f6-native-linux-arm64-docker-package-2026-09-20-r1.json](f6-native-linux-arm64-docker-package-2026-09-20-r1.json)
- [macos-arm64-packed-node-browser-g4-2026-09-18-r1.json](macos-arm64-packed-node-browser-g4-2026-09-18-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Use public root, Node and browser exports through small external consumers on the current Mac. A normal build/local package handoff may be used; package reproducibility and version/predecessor work are not this milestone.

2. Against native Hub, prove discovery, Node TLS and invitation leaf pin, claim/replay, reads/history, cursors/ETags, typed errors, rotation/revocation, outage and restart recovery.

3. Use a real browser. Web PKI/CORS suffices for reads with provisioned credentials; invitation pairing requires a caller pin-capable transport. Without it, fail before network I/O. Document and demonstrate an actually usable local credential-provisioning path.

4. Test the rich public surface, events and command safety against the Protocol reference/conformance harness. Do not expect unsupported rich operations from current Hub.

5. Compare field/unit/null/zero/order/staleness semantics with Swift and HA on the same dataset. Keep credentials caller-owned and out of logs/evidence.

## Next action and completion

Prepare external Node/browser consumers and reference-contract checks while Hub establishes its native runtime; use its auth/read handoff without waiting for all Hub functionality.

Pass: Public Node/browser use works against the appropriate contract, including real-browser trust/CORS and recovery; integrated data results agree with the native Hub.

Current milestones: MAC-3, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (TS-01, TS-02, TS-03) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
