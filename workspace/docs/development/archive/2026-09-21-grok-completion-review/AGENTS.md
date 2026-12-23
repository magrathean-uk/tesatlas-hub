> Archived copy, kept as a record. Do not follow it as current instructions; `workspace/AGENTS.md` applies.

# Teslatlas service workspace

## Scope and authority

Read `WORKSPACE_AUTHORITY.md`, `docs/development/MASTER_PLAN.md`, then the assigned
product's `docs/development/PLAN.md` and `STATUS.json`. Use live evidence for progress;
keep historical status out of these durable instructions. The immediate outcome is
the working six-product solution on the current Mac through MAC-0–MAC-5. Packaging, distribution
and older-platform floors are deferred; the F0–F7 ledger is retained backlog.

- Do not inspect, edit, build, test, clean or delegate `app/`, its tasks or tooling.
- The native Hub control app in hub/macos/ is in scope; the separate app/ is not.
- Viewer is deferred. x86/x86_64/amd64/Intel/Azure work remains paused.
- Preserve independent `main` trees, existing changes, private data and original receipts.
  Do not reset, clean, stash, force push or replace live Git storage.
- Source commits/pushes follow explicit task authority. GitHub is source storage:
  no CI, releases, tags, binary publication, signing or production actions.
- Real Tesla access, public ingress, collection and vehicle actions require separate
  explicit authority. Closed runtime cohorts and credentials stay closed.

## Models and delegation

- Prefer `gpt-5.6-sol`: medium for routine implementation, high for coordination,
  cross-repository changes and independent technical review.
- Use `gpt-5.6-luna`: low for mechanical extraction, medium for bounded read-only
  exploration. Escalate to Sol/high when evidence is ambiguous or checks fail.
- Reserve xhigh/max for demonstrated hard problems or an explicit request. Terra
  is an optional bounded implementation worker; Sol remains the default. No fast mode.
- Select model and effort explicitly when supported. These are workflow defaults,
  not a claim that Markdown changes the running model. Do not silently substitute.
- Delegate independent work with fresh context, exact paths, a deliverable and a stop
  condition. One writer per repository; coordinator owns root plans, Hub owns shared
  runtimes. No nested delegation unless assigned. Agent counts are ceilings, not targets.
- Follow `docs/development/COORDINATION.md` for dispatch and acceptance.

## Efficient execution

Use `rg` and targeted reads. Use codebase-memory-mcp when available; otherwise use
bounded source searches. Do not search `vendor/`, `upstream/`, `repository-roots/`,
`fixtures/teslamate-postgres/` or `TeslatlasCore.xcframework/`. Never delete
`repository-roots/`. Use rust-docs/context7 for relevant documentation when available.

Check current paths/toolchains before using `scripts/dev/` wrappers. Only one heavy
build or VM installation may hold `/Users/owner/dev/teslatlas-lab/locks/heavy-build`.
Run focused checks for changed behavior and required acceptance; rerun broader checks
only for a concrete reason. Verify ordinary user paths and exact artifacts, not just
builds. Reuse valid evidence without broadening its claims. Keep status updates concise.
