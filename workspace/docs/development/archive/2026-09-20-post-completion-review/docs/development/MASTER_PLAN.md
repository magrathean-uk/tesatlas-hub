# Master plan — working macOS product first

Revision: 2026-09-20. **MACOS_WORKING_PRODUCT_ACCEPTED.**
MAC-0 through MAC-5 passed on the current Apple-silicon Mac and independent
Sol/high review returned `ACCEPT_NO_P1_P2_P3`. Packaging, distribution and the
wider cross-platform programme remain deferred or unaccepted.

Deliver a usable integrated product on the current Apple-silicon Mac from the six
existing repositories. Native Hub, its own Mac UI/CLI, native Edge, public SDK
consumers and Home Assistant must work together.

## Starting point

G0–G7, the bounded historical HA Container journey and F0 requirements mapping
were accepted foundations. The current Mac execution subsequently accepted the
native Hub/UI, Edge, Protocol, TypeScript, Swift and Home Assistant paths, then
completed one owner-authorized read-only real-data integration and recovery journey.

[REASSESSMENT.md](REASSESSMENT.md) records the starting Git heads and historical
limits. The final current state is in
[MACOS_RUNTIME_MANIFEST.json](MACOS_RUNTIME_MANIFEST.json). The retained synthetic
Hub remains active on loopback; the bounded real-data test runtime and its temporary
database, role, tunnels and recovery secrets were removed after evidence capture.

## Architecture

| Component | Role in this milestone | Boundary |
| --- | --- | --- |
| Hub + hub/macos/ | Native service, storage, import/collectors, operator UI/CLI | Owns durable data, pairing and supported Hub APIs |
| Edge + pinned receiver | Optional native telemetry ingress and encrypted spool | Hub pulls; durable commit precedes ACK; no account credentials in Edge |
| Protocol | Contract/schema/conformance authority | Current-Hub, rich Protocol and Edge profiles remain distinct |
| TypeScript | Native Node and real-browser consumers | Actual Hub API; rich surface tested separately against its contract reference |
| Swift | External native macOS consumers of four libraries | Each library retains its public contract binding |
| Home Assistant | Supported runtime in the existing Mac-hosted ARM64 guest | Calls native Mac Hub through a scoped private TLS connection |

The separate app/ and Viewer are excluded. Do not invent another frontend, relay
or orchestration framework. Fix existing user paths and add only the development
launch support they need. HA hosted on this Mac does not mean a native macOS HA daemon.

## Milestones

| ID | Required result | Prerequisite |
| --- | --- | --- |
| MAC-0 | Owned development environment and repeatable source-run launch | Runtime ownership, disk and toolchain checks |
| MAC-1 | Standalone native Hub and its UI/CLI, durable data and recovery | MAC-0 |
| MAC-2 | Native optional Edge/receiver delivery, faults and recovery | Hub delivery/storage subset of MAC-1 |
| MAC-3 | Protocol and TS/Swift public consumers with correct trust/contracts | Hub auth/read subset; reference checks are independent |
| MAC-4 | HA normal UI, polling, entities, reauth and restart against Mac Hub | Hub auth/read subset and private guest connectivity |
| MAC-5 | Integrated data/recovery demonstration and usable operator handoff | MAC-1–4 and fresh authorized real-data input |

[NEXT_PHASE_PLAN.md](NEXT_PHASE_PLAN.md) defines work and pass conditions.
Product plans assign bounded work; [TASKS.json](TASKS.json) records priorities.
Do not wait for all of a product or old F gate when only a specific API is needed.

## Completion and backlog

`MACOS_WORKING_PRODUCT_ACCEPTED` is now satisfied: every MAC milestone passed on
the current Mac, the source-run operator path is documented, one fresh authorized
read-only TeslaMate import drove matching consumers and isolated recovery, and
independent review found no P1/P2/P3 issue.

The accepted import does not prove live Tesla access, passive collection, public
ingress or vehicle commands. The broader F5 live-data matrix and full F0–F7 solution
remain unfinished backlog. This Mac milestone does not claim cross-platform completion.

Later packaging, public distribution and platform floors remain in the
[F0 ledger](F0_ACCEPTANCE_LEDGER.md) and
[pre-reassessment archive](archive/2026-09-20-coordinated-reassessment/manifest.json).
F0's state/source columns contain historical checkpoints and later annotations;
current scope and priorities are controlled by this plan, not those old columns.
