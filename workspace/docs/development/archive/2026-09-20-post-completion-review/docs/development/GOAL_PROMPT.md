# macOS-first goal — draft, not sent

Prepared 2026-09-20. Use GPT-5.6 Sol / High as coordinator default. This replaces
the previous immediate F0–F7 directive; its original text/results remain archived.
This file does not create or change any native goal.

~~~text
/goal Make Teslatlas a working integrated product on the current Apple-silicon Mac, using Hub, Protocol, TypeScript SDK, Edge, Swift SDK and Home Assistant. Prioritize functional user journeys and reliability. Defer packaging, installers, public distribution/catalog admission, predecessor package lifecycles, additional operating systems and older OS floors.

Read WORKSPACE_AUTHORITY.md, AGENTS.md, docs/development/{MASTER_PLAN.md,NEXT_PHASE_PLAN.md,REASSESSMENT.md,TASKS.json,ENVIRONMENT.md}, then the assigned product PLAN/STATUS. Execute MAC-0 through MAC-5 from the current source state. Preserve accepted evidence; do not restart the old F0-F7 programme or treat package/synthetic receipts as proof of the current Mac product.

First reconcile interrupted-run/runtime ownership and disk space: the last audit found the retained Debian guest running and about 28 GiB free. Do not stop another task's runtime or discard its data. Run Hub, its own control app under hub/macos/, Edge/receiver and SDK consumers natively. Use the existing owned ARM64 guest only for a supported HA runtime and scoped private connectivity. No old-OS provisioning or packaging campaign.

Establish a simple source-run native Hub with fresh owned config, strict trust/auth and durable test data. Make its own UI/CLI, setup, import/storage/migrations, supported API/sync/export, diagnostics, local collector emulation and functional backup/recovery work. Integrate optional Edge with pinned dependencies and prove encrypted bounded spooling, durable commit before ACK, deduplication and outage/restart recovery. Keep Hub independently usable.

Run public TS Node and real-browser consumers, all four Swift libraries through external Mac consumers, and Protocol conformance. Keep rich Protocol, deployed compatibility, current-Hub and Edge profiles distinct; never invent unsupported Hub routes. Browser invitation pairing needs a caller pin-capable transport and must fail closed without one. Complete HA normal UI/polling/entity/reauth/restart against native Mac Hub over a private guest-to-host TLS route.

Complete one integrated data/recovery demonstration with matching Node/browser/Swift/HA views, clear errors and usable build/start/stop/status/log/backup instructions. Prepare synthetic data and local collector emulation autonomously. The final normal-use demonstration needs at least one fresh owner-authorized real-data path: named read-only import or bounded passive input/owner-run capture. Never access Tesla accounts, expose public ingress, collect real telemetry or issue vehicle actions without separate explicit authority. If input is unavailable, finish independent work, report integrated synthetic progress and request the exact missing input; do not claim real use or live collection.

Use Sol medium for routine implementation, Sol high for architecture/integration and independent review, and Luna low/medium for bounded research. Prefer a small useful team, fresh concise briefs, one writer per repository and one shared-runtime owner. Do not repeat the broad reassessment or launch 10-20 agents by default. One heavy build/VM installation holds the lab lock. Follow measured disk limits, preserve independent main trees/existing changes, and use focused checks and concise evidence.

This goal authorizes focused source changes, local builds/tests and isolated Mac runtime work, plus validated source-only commits/pushes to the six existing GitHub repositories when useful. GitHub remains source storage. No CI, release, tag, binary asset publication, signing/notarization, HACS submission or production deployment. No reset, clean, stash, force push or replacement of live Git storage.

Do not inspect, edit, build, test, clean or delegate app/ or its tasks/tooling. Viewer and x86/amd64/Intel/Azure stay excluded. Keep automation paused and archived cohorts/credentials closed. Continue each ready functional work package, fix observed defects and maintain accurate coordinated status. Accept MACOS_WORKING_PRODUCT_ACCEPTED only after MAC-0 through MAC-5 and independent review pass; do not claim the wider cross-platform full solution complete. Deliver the working source-run setup and concise operator guide with exact remaining limits.
~~~
