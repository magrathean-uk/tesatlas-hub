# Teslatlas focused ideas

> **Archive index.** Items 1 to 11 are plans and cards of August 2026 and earlier.
> Since 2026-08-14 they are historical and non-dispatchable, whatever a card says
> about its own state. Item 12 is newer research. Active development is main-only; see
> [programme plan](../docs/development/MASTER_PLAN.md).

These research cards are retained as historical source material.

1. [Focused product roadmap](FOCUSED_PRODUCT_ROADMAP.md) — Rewind, charging
   habits, session explorer, Conditions, visual Journey Albums, metric replay,
   and real Apple Shortcuts.
2. [Release hardening research](RELEASE_HARDENING_RESEARCH.md) — current
   release audit, hardening decisions, App Attest boundary, and verification.
3. [App-only implementation plan](PLAN.md) — source reuse map, dependency graph,
   vertical slices, multi-agent workflow, validation, and merge strategy.
4. [Sendable inactive goal](GOAL.md) — exact app-only scope and execution
   contract for a supervising development task.
5. [Multi-agent development](MULTI_AGENT_DEVELOPMENT.md) — official-source
   worktree, task-slicing, reviewer, and merge model.
6. [M9 controller release proof](M9_CONTROLLER_RELEASE_PROOF.md) — clean
   release-branch archives, paired-device proof, and final evidence. Never send
   this card to Fleet.
7. [Progress ledger](PROGRESS_LEDGER.md) — current controller/app gates and
   exact receipts.
8. [Current app branch audit](CURRENT_APP_BRANCH_AUDIT.md) — inherited
   `feature/app-local-intelligence` code: reusable seams vs required repairs.
9. [M0.6 compiler repair](M0_6_SWIFT_BASELINE_REPAIR.md) — blocks all Swift
   product work until the inherited one-line parser error is separately proven
   and repaired.
10. [M1a candidate recovery](M1A_CANDIDATE_RECOVERY.md) — preserve the isolated
   snapshot candidate only if its full deterministic validation and reviews pass.
11. [M0.7 Fleet validation bootstrap](M0_7_FLEET_VALIDATION_BOOTSTRAP.md) —
    controller-only exact-command admission needed before app cards can run
    their own Swift gates under the scheduler.
12. [Hub ideas from the source project's Rust roadmap](HUB_IDEAS_SOURCE_RUST_ROADMAP.md):
    research of 18 October 2026, asked for by the owner. It ranks 15 ideas and
    lists six follow-ups. It assigns no work:

    | Part | Status on 23 December 2026 |
    | --- | --- |
    | Ideas 1 to 15 | No decision to adopt or refuse any of them is recorded here |
    | Follow-up 2, `write-back charge-cost` | Removed on 19 October (`f19224d5`) |
    | Follow-up 3, rename the generic test handlers | Done in the same commit. The other renaming in this point was not checked |
    | Follow-ups 1, 4, 5 and 6 | No outcome is recorded here. The rule in point 5 is now in [AGENTS.md](../AGENTS.md) |

The cards in [requests](requests/README.md) are retired too, and so are the
recovery goal in `APP_IOS_RECOVERY_GOAL.md` and `M0_7`'s "Current environment".

The branch, candidate and scheduler instructions in these cards describe former
work. They grant no current execution authority. Use the existing main checkouts
and the programme plan for current development.

Everything here is cleanroom research. Nothing here authorises code copying,
remote access, a push, app release, or a Hub change.
