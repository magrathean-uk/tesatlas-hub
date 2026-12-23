# Coordination

Updated 2026-09-20. One coordinator owns priorities, dependency order and acceptance
for the six-product Mac repair sequence MR-0–MR-3. Packaging and platform-floor work is deferred. Root `AGENTS.md` owns the model defaults: Sol for
implementation, coordination and review; Luna for bounded supporting research.
This replaces blanket max-effort assignments. Existing scope and publication authority
remain in `WORKSPACE_AUTHORITY.md`; model choice does not change that authority.

## Dispatch

Keep the critical path with the coordinator. Delegate only independent work that
saves time or improves the result. Prefer two useful implementation/review workers;
use larger read-only waves when breadth warrants them, within the tool concurrency
limit. The owner's requested 10–20 Luna context audits are a reassessment allowance,
not a permanent team size or a requirement to create redundant work.

Give each worker: the question or behavior to deliver, relevant paths and constraints,
source/artifact identity if relevant, owned write paths, acceptance check and stop
condition. Use fresh context and short briefs. Workers return findings, evidence,
changed paths, checks and unresolved dependencies; no raw logs or copied plans.
They do not delegate again unless specifically assigned to coordinate.

One writer per repository. The coordinator owns root planning records; each assigned
worker owns only its declared product paths. Hub owns shared VMs, fixtures, installers
and integrated runtime cohorts. Read-only workers may overlap, writers may not.
Confirm an old worker has stopped before transferring ownership. Archived tasks stay
historical; use bounded subagents rather than persistent per-product queues.

## Acceptance and handoffs

Select the next missing Mac user-visible outcome from `NEXT_PHASE_PLAN.md`. The F0
ledger retains broader backlog and does not override the current Mac-first scope. Implement, run focused checks, exercise the ordinary path and record evidence.
Keep code readiness, package reproducibility, installed behavior and real-data proof
separate. Independent Sol/high review is required for material cross-product,
credential/data-loss, installer or acceptance decisions; trivial docs need a direct
consistency check. Fix concrete review findings, then check only affected assertions.

Use a small handoff: source commit plus relevant dirty-file digest, artifact/hash,
profile/catalog identity, target/toolchain, invocation, result, limitations and cleanup.
Never relabel a local-unpublished cohort as a reachable source distribution. Update
product STATUS and the root ledger/task records on meaningful acceptance or blockers.
Do not rewrite immutable receipts or treat a metadata commit as the tested source.

Continue independent work when an input is missing. Request exact external inputs
when the dependent action is ready. Never convert mandatory work to optional scope
or accept the complete solution while a mandatory gate remains open.

## Runtime ownership and reporting

Acquire the shared heavy-job lock atomically and record its actual owner/PID. Confirm
stale ownership before removing a lock. Only one heavy build or VM installation runs
at once; follow `ENVIRONMENT.md`, reuse retained artifacts and stop idle guests.

Keep automation paused. Do not resume archived queues or start a second coordinator.
A documentation rewrite does not create, pause, resume or complete a native goal.
Report meaningful results, evidence, blockers and the next action in concise prose.

## Guidance basis

OpenAI recommends concise layered instructions, outcome-focused prompts and bounded
parallel work with effort matched to complexity. Sol preference is the owner's local
choice; the callable model catalog determines actual availability. Reviewed 2026-09-20:
[AGENTS.md guidance](https://learn.chatgpt.com/docs/agent-configuration/agents-md),
[subagent guidance](https://learn.chatgpt.com/docs/agent-configuration/subagents),
[prompting guidance](https://learn.chatgpt.com/docs/prompting#prompting-codex).

## Owner check-in arrangement — current

The earlier implementation task ran and marked its goal complete. This planning
task subsequently reviewed it only at the owner's request. The replacement repair
directive is drafted, not sent. Use one implementation coordinator with bounded
workers and MR-0–MR-3; do not recreate a fleet of persistent product tasks.

The owner checks in here when wanted. No background polling, monitoring automation,
scheduled wakeups or unsolicited cross-task messages. Required inputs and execution
updates belong in the implementation task. See [LAUNCH_MACOS_TASK.md](LAUNCH_MACOS_TASK.md).
