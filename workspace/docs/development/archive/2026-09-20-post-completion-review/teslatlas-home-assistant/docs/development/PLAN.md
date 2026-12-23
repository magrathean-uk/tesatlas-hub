# Home Assistant — normal use against native Mac Hub

Revision: 2026-09-20. Current directive drafted; Mac acceptance pending.
Follow [workspace authority](../../../WORKSPACE_AUTHORITY.md),
[master plan](../../../docs/development/MASTER_PLAN.md) and
[MAC-0–MAC-5 directive](../../../docs/development/NEXT_PHASE_PLAN.md).
Use the Sol-first policy in the root AGENTS.md. The coordinator owns this plan
rewrite; future workers own only their assigned product paths.

## Current evidence

Publication HEAD b8747341; source/payload handoff dfb2b050. The historical synthetic Debian HA Container 2026.8.3 journey passed config-flow APIs, polling, entity semantics, reauth/reload/restart and redaction. Current headed Mac-hosted operation is not accepted.

Retained receipts:
- [ha-debian-arm64-container-lifecycle-acceptance-2026-09-19-r1.json](ha-debian-arm64-container-lifecycle-acceptance-2026-09-19-r1.json)
- [f6-current-source-payload-handoff-2026-09-19-r1.json](f6-current-source-payload-handoff-2026-09-19-r1.json)

Repository HEAD, accepted implementation source and runtime identity are distinct.
Historical acceptance stays bounded; no receipt is rewritten by this plan.

## Immediate work

1. Use the supported HA Container/runtime in the existing Mac-hosted ARM64 guest after Hub reconciles ownership and engine readiness. Do not invent a native macOS daemon or provision an extra guest.

2. Connect to native Mac Hub over a scoped private guest-to-host route with matching TLS hostname/SAN, trust and pairing credentials. Guest localhost is not the host endpoint.

3. Run a headed user configuration/pairing journey, normal scheduled non-overlapping polling, dynamic vehicle/entity add/remove and correct units/zero/null/unknown/unavailable/stale behavior.

4. Exercise outage recovery, same-entry reauth/reconfigure, reload/disable/re-enable, restart, applicable migrations, redacted diagnostics and unload/removal. Preserve required registry/config identity and unrelated HA state.

5. Verify final values against Node/Swift and the same Hub dataset. HACS distribution, HA OS matrices, package replacement/rollback and new payload-reproducibility work are deferred.

## Next action and completion

Prepare the headed user journey and current component configuration; run once native Hub auth/read and private guest connectivity are ready, not after every F1/F3 gate.

Pass: An ordinary user can configure and use HA against native Mac Hub through faults/recovery; entities and registries remain correct without affecting unrelated HA state.

Current milestones: MAC-4, MAC-5. The overall Mac outcome requires
the MAC-5 authorized real-data demonstration and independent review.
Missing external input blocks its own claim; continue ready synthetic/local work.

## Deferred scope

Packaging/installers, reproducibility, public catalog admission, package predecessor
upgrade/rollback and additional OS/floor validation are later backlog, not current
prerequisites. The wider F0 requirements (HA-01, HA-02, HA-03, HA-04) remain recorded,
with their current-Mac functional portions covered above.
App/Viewer and paused architectures remain excluded. No new native goal,
implementation or runtime was started by this reassessment.
