# F0 acceptance ledger — full Teslatlas solution

State: **ACCEPTED**  
Revision: 2026-09-19  
Scope: Hub, Protocol, TypeScript SDK, Edge, Swift SDK and Home Assistant.

This is the single F0 ledger required by `NEXT_PHASE_PLAN.md`. It maps supported
active claims to their authority, retained evidence and mandatory closure work.
`PARTIAL` means useful evidence exists but the final claim is not accepted.
`OPEN` means the work is independently ready. `INPUT_REQUIRED` is a real external
dependency. A row is not accepted merely because it is listed here.

## Scope and identity

- Active targets: Debian 13 ARM64 and Apple-silicon macOS. Swift's declared iOS 17
  support is SDK-owned and may use only an isolated SDK harness. Viewer,
  x86/x86_64/amd64, Intel Mac and Azure are excluded from this programme.
- Product candidate: `2026.36.2`. Wire identities remain separate:
  `hub-http-v1@1.0.0` (`b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926`),
  rich Protocol `1.0.0`–`1.2.0`, and `edge-delivery-v2@2.0.0`.
- Accepted G0–G7/HA receipts remain immutable historical evidence. Current `main`
  source must be revalidated where later commits or a broader claim are involved.

| Product | Current `main` | Runtime source identity in retained acceptance | Tracked state at activation |
| --- | --- | --- | --- |
| Hub | `c0302c1b830cd2fc62dbb032c3fcd391e3d62a73` | `7fe8cb202c0eb7e291901a9b719d3fbe65c675bc` | clean; recorded build metadata untracked |
| Protocol | `1e46a240826bb8e88e409bac6f2902e08c7785c5` | `05225bd5b2f56885025180d68fedf3a42baaa90b` | clean; local metadata untracked |
| TypeScript SDK | `8c225547d29c123cc6136779187395643b8c6f0a` | `b1cd548fef7ddd26be2637c14bb435480166cef7` | clean; local metadata untracked |
| Edge | `c9965cd2584ed87ab7fbb7fdb0e66084092e9629` | `67650cd989f25835bd185d0d8c0ff4e3c8ff1bb2` | clean; recorded build/cache paths untracked |
| Swift SDK | `f5a359672d1e64f5c79701cb66a2acb89fe4dce5` | `51494612db6aa3d0b0dafd08001ce432befa7fbf` | clean; recorded build/metadata paths untracked |
| Home Assistant | `dfb2b05067a88ba02e6dbfbd6db614f8a99b12f4` | `f650331a1af0cf33cec271bc7eefc0f1201ebd4e` | clean; local metadata untracked |

## Claim map

| ID | Gate / owner | Supported active claim | Authority and reusable evidence | Mandatory pass condition | State |
| --- | --- | --- | --- | --- | --- |
| HUB-01 | F1 / Hub | Hub works alone; companions remain optional at runtime | `hub/docs/architecture/overview.md`, `hub/docs/guides/getting-started.md`; G1/G2 | Fresh ordinary native and container setup succeeds with no companion installed | PARTIAL |
| HUB-02 | F1,F6 / Hub | Source build uses exact Rust/tool dependencies and candidate identity | `hub/Cargo.toml`, `hub/Cargo.lock`, `hub/docs/guides/build-from-source.md` | Clean exported-source build is reproducible and records exact toolchains/dependencies | OPEN |
| HUB-03 | F1 / Hub | Debian 13 ARM64 package, service identity, permissions and systemd lifecycle | `hub/docs/guides/install-debian.md`, `hub/packaging/linux/`, `hub/scripts/build-deb.sh`; G1 is source-run only | Install/start/status/restart/failed candidate/upgrade/rollback/removal pass on retained ARM64 guest | OPEN |
| HUB-04 | F1 / Hub | Apple-silicon macOS 13+ app, CLI and background service | `hub/docs/guides/install-macos.md`, `hub/macos/`, `hub/packaging/macos-service/`; G2 ran macOS 27 source | UI/CLI setup, service control, diagnostics, upgrade and data-preserving removal pass at the declared floor | OPEN |
| HUB-05 | F1 / Hub | Linux ARM64 Compose setup and durable service/data lifecycle | `hub/Dockerfile`, `hub/compose.yaml`, `hub/docs/guides/install-docker.md` | Build/start/restart/update/failed candidate/backup/restore/removal pass without hidden source mounts | OPEN |
| HUB-06 | F1,F3 / Hub | Strict config, TLS, CORS, discovery, pairing, rotation and device revocation | `hub/docs/guides/{configuration,api,cli}.md`; G1/G2/G4/G6 | Final native/container artifacts pass positive, fail-closed and recovery cases | PARTIAL |
| HUB-07 | F1,F3 / Hub | Current/history, opaque cursors, ETags, sync/export and stable errors match public contracts | `hub/docs/guides/api.md`, `hub/src/api/`, Protocol current-Hub profile; G1–G6 | All documented routes and bounds pass against final artifacts; unsupported rich routes remain explicit | PARTIAL |
| HUB-08 | F1 / Hub | Durable SQLite/catalogue/packs, schema migration, repair and retention | `hub/docs/operations/{runbook,data-and-retention}.md`, Hub storage/migration source; accepted bounded installed cohort `hub/docs/development/f1-storage-recovery-debian13-arm64-2026-09-19-r1.json` | Fresh and upgraded stores pass migration, repair, retention and corruption/failure recovery | PARTIAL |
| HUB-09 | F1,F5 / Hub | TeslaMate import preserves supported history and parity | `hub/docs/releases/migration.md`, `hub/docs/development/teslamate-parity-evidence-2026-09-09.md` | Synthetic harness passes, then a fresh owner-supplied named export proves counts/order/bounds/exclusions | INPUT_REQUIRED |
| HUB-10 | F1,F5 / Hub | Legacy and Fleet adapters have correct credential/trust/retry behavior | `hub/docs/guides/fleet-setup.md`, collector source; local emulation allowed | Complete local-emulation failure/recovery passes; real passive assertions await F5 authority/input | PARTIAL |
| HUB-11 | F1,F6 / Hub | Backup, credential recovery, restore, upgrade, rollback and data-preserving uninstall | `hub/docs/operations/backup-and-recovery.md`, `hub/docs/releases/upgrade.md` | Verified backup restores identity/config/data into ordinary installation; failed candidate and prior package recovery pass | OPEN |
| HUB-12 | F2,F6 / Hub | Receiver/command-proxy dependencies are exact, pinned and optional | `hub/packaging/{fleet-telemetry-bridge,tesla-command-proxy}/`, legal/tool locks | Source, toolchain, legal, config, topology and lifecycle are content-bound for active targets | OPEN |
| HUB-13 | F6 / Hub | Six-active-repository source catalog is reachable, immutable and excludes Viewer | `hub/tools/companions/catalog-current.json`, `hub/packaging/components.json`, bootstrap scripts | Non-empty exact-commit catalog installs/updates/statuses/rolls back/removes all six active sources only | OPEN |
| EDGE-01 | F2 / Edge | Pinned receiver, decoded envelope validation, mTLS separation, bearer isolation and safe listener topology | `teslatlas-edge/docs/{architecture,hub-delivery-contract}.md`, receiver lock/build scripts | Final native/container configs prove receiver-first order, raw TCP mTLS, strict decoded inputs and least-privilege secret access | PARTIAL |
| EDGE-02 | F2 / Edge | Encrypted bounded spool, backpressure, stable identity, gap/disposition, format guards, doctor/status and credential rotation | Edge `src/{spool,runtime,config}.rs`; G5 | Quota/degraded/fault/migration/restart/rotation cases and operator diagnostics pass against exact F1 Hub | PARTIAL |
| EDGE-03 | F2 / Edge+Hub | Hub commit precedes occurrence-bound ACK; retries deduplicate without loss | Edge delivery profile and G5 | Full gap, lost ACK, transaction fault, outage/restart and conflicting-identity matrix passes | PARTIAL |
| EDGE-04 | F2,F6 / Edge | Debian ARM64 native, Apple-silicon package and Linux ARM64 Compose paths | Edge `docs/operations/`, `packaging/`, `Dockerfile`, `compose.yaml` | Each path installs/configures/starts/statuses/doctors/rotates credentials/upgrades/rolls back/removes with spool preservation | OPEN |
| EDGE-05 | F2,F6 / Edge | Backup/restore, diagnostics and spool-format rollback/removal are operator-usable | `teslatlas-edge/docs/operations/upgrade-backup-recovery.md`; no complete CLI lifecycle proof | Backup/restore/doctor/status/rotation commands and docs pass on ordinary paths, including invalid candidate recovery | OPEN |
| PRO-01 | F3 / Protocol | Rich HTTP/SSE/commands/metadata profiles `1.0.0`–`1.2.0` are source-neutral and mutually consistent | Protocol schemas/OpenAPI/events/examples/fixtures/conformance; historical local gates | Native and ARM64 Docker gates pass from clean source; every prose/machine conflict is resolved | PARTIAL |
| PRO-02 | F3 / Protocol | `hub-http-v1@1.0.0` is exact across Hub, TS, Swift and HA | Protocol profile; G3; current bytes match in all four consumers | Final current-source bindings remain byte-identical and independent adapters fail closed | PARTIAL |
| PRO-03 | F2,F3 / Protocol | `edge-delivery-v2@2.0.0` defines pull/ACK/gap/durable disposition | Protocol Edge profile; G3/G5 | Final Edge/Hub implementations pass every conformance case without validator weakening | PARTIAL |
| PRO-04 | F6 / Protocol | Deterministic developer bundle works natively, offline and in ARM64 Docker | `teslatlas-protocol/tools/check`, `Dockerfile`, `docs/docker.md` | Clean bundle contains schemas/profiles/checksums/licences/docs and passes install/update/rollback/removal | OPEN |
| TS-01 | F3 / TypeScript | Root, Node and browser exports implement the 20 rich-profile operations, typed errors/events/commands and caller-owned state | TS `package.json`, `README.md`, `docs/api.md`, tests | Clean packed external consumers pass complete claimed surface and recovery | PARTIAL |
| TS-02 | F3 / TypeScript | Current-Hub Node/browser adapter provides discovery, claim/rotation and bounded reads | TS current-Hub source; G4; independently accepted source/test boundary at `3cc72520c6d857b20e10129be039965f4ca1f4ab` | Resolve invitation `tlsPin` boundary: capable Node transport enforces pin or the public profile/support claim is explicitly corrected; browser retains normal PKI | ACCEPTED |
| TS-03 | F3,F6 / TypeScript | Deterministic npm archive, Docker development/consumer tooling and declared Node/npm/browser floors | TS lock/build/pack scripts, `Dockerfile`, `docs/docker.md`; G4 used Node 26.7/npm 11.19/Chrome 153 | Declare evidence-backed floors, reproduce archive, and prove clean native/Docker install/update/removal on ARM64 and Apple silicon | OPEN |
| SWIFT-01 | F3 / Swift | Four public libraries remain separate: HubSDK, Commands, HubV1Compatibility, CurrentHub | `teslatlas-sdk-swift/Package.swift`, README, architecture | Correct the plan's “three products” wording; all four libraries build and their contract boundaries pass | OPEN |
| SWIFT-02 | F3 / Swift | Swift 6, iOS 17+, macOS 14+ and supported Linux ARM64 transports | Swift package/readmes/Dockerfile; G6 only macOS 27 | SDK-owned iOS 17 harness, macOS 14 consumer and Linux ARM64 consumer pass without App tooling | OPEN |
| SWIFT-03 | F3,F6 / Swift | Strict Protocol provenance and deterministic SwiftPM source lifecycle | Swift README/dependency gate currently cite historical `79ced4c…`; current Protocol head is distinct | Bind exact intended Protocol source/content, then clean resolve/build/update/removal and catalog install pass | OPEN |
| HA-01 | F4 / HA | UI config, pairing, scheduled polling/concurrency/backoff, dynamic vehicles, zero/unknown semantics, migration/translations, reauth/reconfigure, reload/disable/unload and redacted diagnostics | HA component/README/tests; accepted bounded Container receipt | Final Hub plus headed user journey pass with registry/config identity and unrelated state preserved through migration and dynamic add/remove | PARTIAL |
| HA-02 | F4,F6 / HA | Debian ARM64 Container, selected existing supported HA OS/VM compatibility and documented manual install | HA `compose.yaml`, `README.md`, `docs/docker.md` | Record exact HA/Python/Docker floors; manual, Container and selected HA OS/VM-compatible install/update/status/rollback/removal pass; Compose pins immutable image digest | OPEN |
| HA-03 | F4 / HA | Component/image replacement, invalid-candidate rollback, backup/restore and unrelated-state preservation | HA Docker/rollback docs; prior receipt lacks complete replacement journey | Headed replacement and rollback preserve config entry, devices, entities, credentials and unrelated HA state | OPEN |
| HA-04 | F6 / HA | Deterministic HACS-shaped component handoff includes manifest, migrations, translations and profile; no HACS publication is implied | HA manifest/translations/profile/payload manifest | Rebuilt archive/source manifest matches exact bytes, HA/Python support metadata, licences and docs; catalog lifecycle passes | OPEN |
| DATA-01 | F5 / Hub+consumers | Fresh named-source import/parity covers real counts, order, units, null/zero and exclusions | Prepared Hub parity plan only | Owner supplies a fresh read-only named export with provenance and expected scope; redacted receipt passes | INPUT_REQUIRED |
| DATA-02 | F5 / Hub+Edge+consumers | Fresh passive collection proves real mapping, persistence and exposed semantics | Synthetic G5 and prepared harnesses only | Separate explicit passive authority plus fresh capture or owner-run receipt; no commands or wake action | INPUT_REQUIRED |
| DIST-01 | F6 / all | Current operator docs describe candidate `2026.36.2`, active targets and exact limitations | Several Hub install/upgrade guides still describe historical `2026.36.1`; old evidence remains valid | Separate historical reproduction docs from current candidate instructions and verify every command from clean exports | OPEN |
| FINAL-01 | F7 / coordinator | Hub-only and each supported optional composition work from F6 artifacts end to end | No final combined receipt | Fresh install → ingestion/import → durable Hub → TS/browser/Swift/HA → recovery/upgrade/backup/restore/removal; independent review | OPEN |

## Dependency order and external needs

1. Close F1's fresh Debian ARM64 installed Hub lifecycle and correct observed source,
   packaging and documentation defects.
2. In parallel where independent, close current Protocol/SDK package conflicts and
   prepare exact six-source catalog entries; only one repository writer at a time.
3. Run Edge, Mac/floor and HA lanes against the exact accepted Hub artifacts.
4. Request F5 inputs only when the prepared harness and exact requested fields are
   ready. Until then DATA-01 and DATA-02 remain mandatory blockers.
5. Use only F6 artifacts for F7, followed by independent Sol/high review.

F0 is accepted only after an independent review confirms that this ledger covers every
active documented claim, keeps excluded targets out, preserves receipt/source identity
separation and assigns every non-accepted claim a gate and pass condition.

## Acceptance

Accepted: 2026-09-19T11:45:55Z. Independent Sol/high review returned `ACCEPT` after
verifying the six product PLAN/STATUS records, excluded targets, source-versus-runtime
identities, claim coverage, owners and pass conditions. This accepts only the bounded F0
mapping; every `PARTIAL`, `OPEN` and `INPUT_REQUIRED` row remains mandatory in F1-F7.
