# Multi-agent development for Teslatlas

> **SUPERSEDED 2026-08-14.** The worktree/feature-branch workflow below is
> historical and non-dispatchable. New development is main-only under
> [current programme plan](../docs/development/MASTER_PLAN.md).

## Decision

Use many agents for exploration and review. Use one isolated writer per bounded
card by default. Integrate cards serially into `feature/app-local-intelligence`.

This matches OpenAI's current guidance: keep the main agent on requirements and
decisions, delegate bounded independent work, prefer parallel read-heavy work,
and be cautious with parallel writers because they create conflicts. Parallel
coding work belongs in separate Git worktrees.

Sources:

- [Codex best practices](https://learn.chatgpt.com/guides/best-practices)
- [Codex subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents)
- [Codex worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees)
- [Codex long-running work](https://learn.chatgpt.com/docs/long-running-work)

## Teslatlas agent roles

| Role | Model | Effort | Job | Writes? |
|---|---|---:|---|---:|
| Supervisor | Sol | max | Split the card, guard scope, identify risks | No |
| Repository research | Luna | max | Trace code, reuse seams, tests, platform constraints | No |
| Implementation | Luna | max | Make the smallest accepted app-only change | Yes, isolated worktree |
| Independent review | Gemini Pro | high | Reject correctness, privacy, and test gaps | No |
| Review fallback | Terra | max | Only if Gemini cannot review | No |
| Final integration review | Sol then Gemini | max/high | Two mandatory sequential approvals | No |
| Controller | Main task | — | Own base SHA, Hub quarantine, integration, proof ledger | Only integration |

Luna research and implementation have no fallback. If Luna is unavailable, the
card pauses. A generic replacement model would break the requested execution
contract.

## Safe flow

```mermaid
flowchart LR
    A["Accepted app base SHA"] --> B["Sol scopes one card"]
    B --> C["Luna explores repository"]
    C --> D["Luna writes in isolated worktree"]
    D --> E["Deterministic focused tests"]
    E --> F["Gemini independent review"]
    F -->|reject| C
    F -->|approve| G["Local integration branch"]
    G --> H["Sol final review"]
    H --> I["Gemini final review"]
    I --> J["Controller verifies paths and integrates"]
    J --> K["Next card starts from new SHA"]
```

## Parallel versus serial

| Work | Parallel? | Rule |
|---|---:|---|
| Source exploration | Yes | Split by domain; return evidence and file references |
| Official documentation research | Yes | Give each researcher a narrow API/platform question |
| Baseline tests | Yes | Read-only commands with separate logs |
| Independent reviews | Yes | Separate process/worktree; never candidate author |
| Two visual Album concepts | Yes | Only approved `candidate_count: 2` design card |
| Core/FFI/schema writes | No | One Luna writer; integrate and test before next card |
| Swift UI using the same files | No | Start from accepted preceding commit |
| Final app branch integration | No | Controller-owned, explicit commit/path audit |

## Card format

Every card says:

1. Goal.
2. Exact typed `required_base_commit`, `require_clean_base: true`, and
   `denied_sibling_paths: [hub]`.
3. Owned and forbidden paths.
4. Dependencies and reusable code seams.
5. Product/truth/privacy contract.
6. Deterministic fixtures and commands.
7. Definition of done.
8. Rollback condition.
9. Required provider/model/reasoning evidence.

Cards containing `__PLACEHOLDER__` prose are non-dispatch templates. After the
predecessor is accepted, the controller materializes a request copy with the
exact lowercase 40-hex base, clean-base flag, Hub sibling deny, exact accepted
controller commit, and required completed-task receipt digests. Unresolved
markers are rejected before provider selection. The submitted app checkout is
identity-bound and revalidated immediately before every start/resume; a clean
same-SHA replacement is not equivalent.

M0's controller-safety repair is the only bootstrap exception because the old
controller cannot enforce the schema it is adding. That implementation runs
from an exact clean detached Fleet checkout beneath a controller-owned macOS
Seatbelt deny for the real Teslatlas service tree and a synthetic sibling
fixture. Every later Teslatlas process is scheduler-scoped and receives an
authoritative OS deny for the real Hub.

This follows OpenAI's recommended prompt structure: goal, context, constraints,
and “done when”. Subagent prompts also state how work is divided, whether to
wait, and the exact summary required.

## Merge design

The feature branch seed is the dirty-source checkpoint
`5c654dddcca44a44149e27054f3c93964e73f786`; its current clean tip is
`7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`. Every Fleet worktree starts from
the exact current accepted tip, not stale Git `main`. Existing roadmap-looking
code at that tip remains inherited work until a card's own receipt accepts it.

```mermaid
gitGraph
   commit id: "checkpoint 5c654ddd"
   branch feature/app-local-intelligence
   checkout feature/app-local-intelligence
   commit id: "baseline"
   branch fleet-m1a
   checkout fleet-m1a
   commit id: "Luna M1a"
   checkout feature/app-local-intelligence
   merge fleet-m1a id: "reviewed M1a"
   branch fleet-m1b
   checkout fleet-m1b
   commit id: "Luna M1b"
   checkout feature/app-local-intelligence
   merge fleet-m1b id: "reviewed M1b"
```

Later merge to `main` remains manageable because each card is a small reviewed
commit with explicit ownership. Conflicts are resolved once, in dependency
order, against the then-current `main`; the dirty checkpoint is never recreated
from an older remote commit.

## Current card sequence

1. M0.2: request-scoped Luna/max Fleet route — passed; see progress ledger.
2. M1: frozen truth snapshot, nil telemetry, private vault, conditions truth.
3. M2: Deep Session Explorer.
4. M3: Conditions Explorer and metric-coloured replay.
5. M4: five encrypted saved places and Charging Habits.
6. M5: Trust-labelled Rewind.
7. M6: exactly five local read-only App Shortcuts.
8. M7: immutable Journey Albums and production vector PDFs.
9. M8–M9: Release hardening, simulator, paired device, Catalyst/archive, and
   final independent review.

## Non-negotiable proof

- No Hub path or Hub protocol change.
- No remote/GitHub write.
- One frozen receipt per analytical output.
- Missing data never becomes zero/false.
- No secrets or raw private locations in logs, exports, or filenames.
- Test, simulator, physical-device, and signed-archive proof remain separate.
- A card is not accepted because an agent says it is done; its exact diff,
  commands, evidence, and independent verdict must agree.
