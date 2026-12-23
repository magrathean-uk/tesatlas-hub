# Product specification — current Mac milestone

Provide a usable self-hosted data product on the owner's current Apple-silicon Mac
from the existing six repositories. Hub owns durable data and works alone. Optional
integrations must not become prerequisites for basic setup.

Hub runs natively with its own Mac control UI/CLI, import/collection adapters,
storage/migrations, supported reads/sync/export, trust/pairing, diagnostics and
functional recovery. Edge provides optional native ingress with mTLS, bounded
encrypted spooling and Hub commit-before-ACK. Use the pinned command proxy only
where an existing Fleet path needs it; tests never send vehicle actions.

Protocol separates rich, current-Hub and Edge contracts. TypeScript serves Node
and browser consumers; Swift exposes four separately bound libraries. Test rich
contracts with their reference/conformance harness, not invented Hub routes.
Credentials stay caller-owned.

HA uses a supported runtime hosted on the Mac and calls native Hub over private
TLS. Prove normal UI, polling/entity and recovery paths; no native macOS HA daemon.
SDK examples suffice for consumption; no additional product frontend is needed.

The outcome is observable data flow, consistent semantics, durable restart, clear
failures and a usable operator guide. Synthetic data/emulation establishes local
behavior; real-data/live-collection claims need fresh input and authority. At
least one authorized real-data path must drive the normal-use demonstration.

Packaging/distribution and other OS/floor targets are subsequent work.
App/Viewer and paused architectures stay excluded. Current pass conditions are
in [NEXT_PHASE_PLAN.md](NEXT_PHASE_PLAN.md).
