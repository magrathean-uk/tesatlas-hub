# Canonical plan QA

Date: 2026-09-08. **Final planning disposition: ready for owner start; all product tasks remain held.** This is document and environment-preparation verification, not product acceptance.

Luna reviewed the master/specification, coordination records and all seven product plans. The coordinator corrected the findings and checked the resulting files. No product tests, builds, installations or collector operations were run during this planning QA.

## Resolved findings

| Initial finding | Final correction |
| --- | --- |
| Hub repository-layout shell script invoked through Python | H2 uses `sh scripts/test-repository-layout.sh`. |
| Hub matrix-registry test invoked without package context | H2 uses `PYTHONPATH=tools/interop python3 -m unittest matrix_runner.test_installed_registry`; the misleading blanket-discovery requirement was removed. |
| Hub Cargo command supplied two test filters | H4 has separate lifecycle and recovery commands. |
| Master governance files were absent during the initial review | `TASKS.json`, `COORDINATION.md`, `ENVIRONMENT.md` and `SUPERSEDED_PLANS.md` now exist and resolve. |
| Viewer B1 omitted a real history/drives UI assertion | B1 requires a bounded drives/history page with expected IDs/order in the actual browser and its receipt. |
| Viewer listed sibling test commands in its own working directory | HA and Edge own their suites; Viewer consumes their integration receipts. |
| Status milestone names did not match product plans | Viewer maps to B1, HA/Edge to B2.1; Swift records global B2 and its owned S2 work explicitly. HA/Edge R1 prerequisites refer to B2.1/B2.2. |
| The first integrated command was implicit | Master and Hub H2 specify the planned thin bootstrap interface, Hub-only selection, rerun behavior and the required final literal invocation/results. The command is clearly a future implementation deliverable. |
| Hub assessment named superseded plans as active | A single root assessment names the canonical authority and bootstrap-first order; its session-created duplicate was removed. |
| A Swift initialization created a redundant task | The actual held Swift task is canonical; the redundant initializer is archived. Registry and status IDs agree. |

## Current disposition

All seven plans follow **B1 → B2 → R1 → D1 → X1**. Hub and Viewer establish the first primary Debian ARM64 bootstrap; optional helpers follow; collection/recovery then precede polished distribution and full platform acceptance. Hub stays independent, App is excluded, and each source root has one owner. Formal installed-matrix admission does not gate the first ordinary bootstrap.

The seven product tasks have saved complete objectives, `WAITING_FOR_OWNER_START`, and `native_goal_state: deferred_by_owner`. The final recheck found no remaining concrete plan path/command blocker after the corrections above. Runtime handoffs, implementation and acceptance results are still future work.

## Coordinator verification

- All seven task IDs are unique and match their product status records, plans and hold states.
- All eight repository HEADs and branches match the initial baseline; the App dirty-file inventory is unchanged.
- All 39 superseded operational plans have existing canonical targets, redirect stubs and byte-exact archived originals checked by SHA-256.
- Canonical Markdown file links and product documentation diff whitespace checks are verified separately from historical archive content.
- Shared environment scripts pass shell syntax checks. Debian ARM64 and minimum-target macOS ARM64 guests are running and accessible; environment details and retained cleanup receipts are in [ENVIRONMENT.md](../ENVIRONMENT.md).

A plan check, prepared VM, source feature or old green suite is not evidence that the integrated product works. B1/B2, TeslaMate parity, package lifecycle and the final installed matrix remain unaccepted until development is explicitly started and their own exit evidence is recorded.

## VM consolidation follow-up

The owner-requested follow-up prepared the canonical `debian13-arm64` and `macos13-arm64` names, verified dedicated-key SSH and passwordless sudo, pinned Debian SSH to port60022, and documented private GUI login access in [VM_ACCESS.md](../VM_ACCESS.md). All seven plan/status access references resolve and their owner hold remains unchanged. Nineteen canonical/assessment Markdown files passed local-link checks; no private password appeared in those files. The VM wrapper passed shell syntax, the Debian template passed Lima validation, and both guests were verified running. Old Colima profiles/data/cache were retired after a read-only workload/data inspection; distinct historical disks remain offline. These checks establish VM preparation only, not product acceptance.
