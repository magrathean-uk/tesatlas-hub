# Teslatlas ecosystem continuation checkpoint

## User pause — 2026-09-08

All seven development tasks and their workers are paused by user direction.
Stop owned builds/tests safely and preserve edits, artifacts and checkpoints.
The 30-minute coordinator automation is paused. Do not resume development,
delegate work, run tests or request runtime approvals until the user resumes.
The objectives below remain unfinished; this pause is not acceptance.

## Objective and authority

Continue the seven existing product goals from the current independent `main`
checkouts until their working-product acceptance criteria are satisfied. The
user requested this plan reconciliation on 2026-09-08 after repeated short
development turns. This checkpoint refines execution order; it does not reduce
the mandatory platform matrix or override the original specification.

Use [the ecosystem specification](../specs/2026-09-05-hub-ecosystem-compatibility.md),
[workspace authority](../../../WORKSPACE_AUTHORITY.md), and the actual
[Hub execution ledger](../../../hub/docs/compatibility/execution-state.json).
Product checkpoints below distinguish current facts from historical evidence.
Do not infer completion from the number of checked boxes or passing unit tests.

## Why the previous handoffs stopped

The goal audit found that the existing native goals were `blocked`. Sending
another message started a normal task turn but did not resume those goals.
Several Hub handoffs also narrowed implementation to a single scaffold or
binding, leaving the rest of the locally actionable path unfinished.

No token budget was set on these goals. The observed short turns are not
evidence of a ten-minute goal budget. Task activity, goal status, and product
acceptance must be reported separately.

The follow-up audit on 2026-09-08 found a successful explicit
`update_goal({status: "blocked"})` transition for each of the seven goals.
No reached token, time, or account-limit error was found in those observed
task records. The current account check reported 30% of the weekly allowance
used and no reached-limit state. Token/time usage counters are accounting,
not evidence of a configured budget. Recheck actual errors if this changes.

The exposed goal tools can inspect, create when no unfinished goal exists, and
mark a goal complete or blocked. They cannot resume or replace an unfinished
blocked goal. Do not mark an incomplete goal complete to manufacture a new one,
or edit internal Codex state. Resuming the native goal requires its supported
user control; ordinary development can still proceed through an explicit task
turn in the meantime.

## Product ownership and execution models

This coordinator and delegation use Astra High. Hub implementation, verification,
goal turns and development reviewers use Sol Medium; the six companion product
tasks, coding, goals and development workers use Terra High.
The model instruction in an older goal is superseded by these later user
directions. A temporary planning pass must be handed back to the development
model before implementation starts.

| Product and existing task | Current plan | Remaining product objective |
| --- | --- | --- |
| Teslatlas Hub — `01a07f89-45cb-7ea2-b96e-aa89de18fd14` | [Hub plan](../../../hub/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Complete the missing Swift runner path, integrate remaining adapters and Edge fixture, prepare reviewed runtime inputs, then collect installed, Docker, lifecycle, bootstrap, data and final cohort evidence. |
| Teslatlas Protocol — `01a07f89-48b6-7143-919f-8b389fbfb1ec` | [Protocol plan](../../../teslatlas-protocol/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Preserve the canonical contract and complete actual-network conformance, public walkthrough, three installed targets, tooling, documentation and final source delivery. |
| Teslatlas TypeScript SDK — `01a07f89-4bdf-7890-8a1b-4d88ad49f2a8` | [TypeScript plan](../../../teslatlas-sdk-typescript/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Verify the public packed Node/browser package with its supported toolchain, complete six installed cells and Docker/consumer evidence, and close documentation and source delivery. |
| Teslatlas Swift SDK — `01a07f89-4e6b-76d0-ae93-cf958ce1becd` | [Swift plan](../../../teslatlas-sdk-swift/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Preserve the reviewed I6/I7 corrections, close real worker/HTTP/cleanup and Apple/Linux runtime evidence with Hub, and finish packaging, documentation and source delivery. |
| Teslatlas Viewer — `01a07f89-5148-7463-b374-7b00232e082c` | [Viewer plan](../../../teslatlas-viewer/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Fix the normal CLI package gate, prove the read-only public-SDK UI through the installed browser lane, then finish Docker, documentation and source delivery. |
| Teslatlas Home Assistant — `01a07f89-54c0-75c0-bcd2-5efc87b408bf` | [Home Assistant plan](../../../teslatlas-home-assistant/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Complete the Hub admission seam and actual scheduled polling, UI, replacement, reauthentication and unload evidence across required targets, then finish Container and source delivery. |
| Teslatlas Edge — `01a07f89-57a9-7831-9162-c1dede446ee9` | [Edge plan](../../../teslatlas-edge/docs/superpowers/plans/2026-09-08-working-product-plan.md) | Complete the pinned receiver/bridge and Hub installed fixture, ACK/restart/service-manager and Docker evidence, retain passive-wire limitations, and finish source delivery. |

Each product plan has a sibling `2026-09-08-goal-checkpoint.json` containing the
actual native goal audit, full proposed objective, ready milestones, dependency
owners and required evidence. These files describe execution; editing them does
not change native goal status.

## Continue through milestones

1. Verify the current checkout and checkpoint, then take the first ready owned
   milestone. After its meaningful tests and review pass, update the checkpoint
   and proceed directly to the next ready milestone within the same goal.
2. Do not finish a development turn solely because a helper, hash binding,
   metadata update, or small scaffold passed. A disabled registry entry is
   correct while its implementation is incomplete; that incomplete code is
   still owned work to finish.
3. A later unavailable runtime does not block earlier source implementation.
   Work on independent product corrections, supported toolchain reproducibility,
   real local process tests, packaging and documentation where authorized.
   Do not rerun unchanged green suites just to remain active.
4. Record each actual dependency with its owner task, missing input, current
   evidence and exact event that unblocks it. Hub alone writes shared Hub source
   and coordinates installed target operations. Product tasks stay within their
   roots unless a new explicit ownership assignment says otherwise.
5. End only when all remaining authorized work truly depends on unavailable
   resources/authority, the user's request changes, a tool/usage limit prevents
   continuation, or the complete goal is achieved. Apply the goal tool's actual
   blocked-state rules; do not fabricate success or repeatedly resume an
   unchanged runtime blocker.

## Runtime and publication boundaries

### Final v1 release testing on owner-provided Azure VMs

Owner direction, 2026-09-08, clarified: finish all other work across all seven
products, including completion of Mac and VPS testing, before Azure is needed.
Azure must not replace or defer those tests. Keep their actual results and any
remaining failures explicit; do not request Azure provisioning/access early.
The owner will then create clean Debian VMs in Azure for ARM64 and x86_64,
available for isolated testing. These VMs are the final owner-provided external
dependency for the ecosystem; their absence must not stop ready development,
integration, test preparation, or existing authorized local verification.

Only after all other work and Mac/VPS tests are complete, the v1 release candidate
is ready, and VM access is supplied, Hub coordinates
actual bootstrap, `.deb`, and Docker testing on both architectures, with companion
owners exercising their applicable installed integrations. Prepare the commands,
packages/images, fixtures and evidence requirements during development. Verify
fresh installation/startup, functionality, restart/persistence and cleanup, plus
applicable upgrade/uninstall behavior. Record exact candidate identities, Debian
version, architecture, commands and results separately for each delivery route.
Do not mark these final gates accepted until observed on the supplied VMs; fix
failures and rerun affected checks before declaring v1 ready. Azure provisioning
belongs to the owner. This direction does not authorize publishing a release,
tags, remote artifacts, or changes to production or the quarantined ARM guest.

The current canonical profile is `hub-http-v1@1.0.0` with content digest
`b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926`.
The currently Hub-bound TypeScript artifact is the 81-member exact-toolchain archive
`03ddddf132185056d60a490bc5237b3f6213d8e212209cfe111be5e09cf0a75c`.
It replaces the older compressed archive `4602b950…` with identical extracted
members. Hub's source pin and ledger are rebound; the SDK owner independently
verified the focused test accepts the new archive and rejects the old one.
The expected owner-staged manifest is
`480226f91ef676461b171b131a0184aed72d94f1748e28752c4dd0d2164f2618`.
Actual owner-only staging and installed runtime remain pending. Viewer is
executing the source-only clean rebuild using the exact Node 26.7.0/npm 11.19.0
recipe; the SDK's source-rebind milestone is complete.
Reverify source/artifact identity when any owner changes its bytes.

The installed acceptance baseline remains 0/21 cells, 0/444 case decisions,
and 0/10 cohorts. Only actual admitted receipts can advance those counts.
Compilation, a fake worker, static Compose validation, a redacted handoff, and
an idle task do not establish runtime acceptance or failure.

Earlier coordinator restrictions on a source-only *turn* must not erase later
runtime and source-publication milestones from the authorized plans. Before a
runtime milestone, Hub must satisfy its source review and isolated-target gates
and apply the original resource authority. The quarantined ARM guest remains
untouched. Production service changes, vehicle commands, new credential owners,
and weakened validators are outside this continuation.

GitHub remains source storage only: no remote CI, releases, tags or artifact
uploads. Local packages and private test evidence are allowed when needed for
verification. Preserve all dirty work and App. Final source publication remains
a separately tracked reviewed phase under the applicable user authorization;
do not automatically commit after each milestone.

## Coordinator behavior

Keep the existing 30-minute review. Read compact task status, actual native goal
state/checkpoints and current verification evidence before sending work. If an
idle task has ready owned work, send the full remaining objective and continuation
rule on its designated development model. Verify that implementation actually
starts; a successful send alone is not sustained progress. If its native goal
remains blocked, state that fact and do not promise automatic continuation.

When Hub supplies a dependency, notify only the affected companion owners and
advance their ready milestone. Do not create new tasks/goals to conceal an
unfinished blocked goal. Notify the user on a meaningful outcome or required
action; routine unchanged checks remain quiet.
