# Hub plan - product brief (PLAN-v2, mode reset)

## G's words
See answers.md next to this file (verbatim). In short: two plans, this one for the Hub and all its subs, the other for App v7; the done line is the Hub beside TeslaMate under a strict legacy-token rule; Goal 2 resumes, trimmed.

## Product
- The Teslatlas Hub: a self-hosted, open-source (AGPL) Rust backend that holds one Tesla owner's data and is the foundation for App v7. Repository magrathean-uk/teslatlas-hub (public), checkout `hub/`, local main 38 commits ahead of origin.
- Subs inside this plan: the hub repo's own parts (compute, protocol, TypeScript SDK); the public mirror repositories teslatlas-compute, teslatlas-protocol and teslatlas-sdk-typescript (meant to be frozen, all drifted from hub/); teslatlas-home-assistant (public, parked but must keep working, pins the retired profile hub-http-v1@1.0.0).
- Outside this plan: the App (its own plan in app/.plan; App v7 consumes the Hub protocol), teslatlas-viewer (excluded), teslatlas-edge and teslatlas-sdk-swift (retired, source preserved).

## Scope of 100 percent
- Hub beta beside TeslaMate: Hub v7 running on G's own setup with App v7 connected, verified on G's phone against the real Hub. TeslaMate stays the token-refresh owner for the whole plan. Where the Hub runs is a G decision at that milestone. The TeslaMate cut-over belongs to a later plan.
- Token rule (G): the legacy Tesla token is never used or refreshed by two instances for longer than a short window that G approves in advance. Default: the Hub never calls Tesla or refreshes with the legacy token while TeslaMate runs, and this is enforced in code and configuration, not by convention. Any overlap test is a G-approved, time-boxed step with a written rollback. Plan the guard and its evidence explicitly.
- Goal 2 resumed and trimmed: accepted parts E, K, S and M plus V1 once accepted are admitted into hub/ under the clean-room rule, then the remaining Goal 2 groups that the beta needs; the qualification-control redesign (M2P-247 to 249) only as far as a part needs it.
- Home Assistant keeps working against the Hub profile the beta serves.
- Nothing is tagged, published, pushed, submitted or deployed to the VPS without G.

## Standing rules (owner, recorded in AGENTS.md and the old plan)
- Own Rust backend. Ideas from the source project are allowed, its code never is. Clean-room for Hub code: clean-side writers get the stubbed mirror and the interface sheet only, run with auto memory off, in a lab mirror that holds no removed code; no demolition diff or review text quoting removed code reaches them. Plan files never quote removed code.
- No vehicle commands, no public ingress, TeslaMate read-only, credentials only in 1Password and never printed, no GitHub Actions or release automation, push only on G's request.
- Simulator, fixture and unit tests never stand in for phone or real-Hub evidence.
- Builds: rustup 1.98.1; scripts/dev/run.sh and the lab's run-mirror.sh; the heavy-build lock; by day one cargo build at 3 jobs and 3 test threads at nice 12; full suites, mutants and independent rebuilds only in the night window 23:00 to 07:00 GMT; at least 30 GiB free; heavy output on the 4TB.
- M00 foundation: "CI" means a local gate script per repository (no GitHub Actions); plus test harness, lint, secrets scan (gitleaks already runs as a global pre-commit hook) and dependency audit.
- Neutral feature copy: features are described as normal measurements.

## Plan home and repositories
- This plan lives in the private workspace repository's .plan/ (magrathean-uk/teslatlas-workspace). The public repositories hub and teslatlas-home-assistant carry a local `.plan` symlink to it that git ignores through .git/info/exclude, so plan files never reach a public repository.
- Every task names the repository its changes land in: `hub`, `teslatlas-home-assistant` or `workspace` (this repository: docs and scripts). Write a `- repo: <name>` line in each acceptance block next to `- files:`; files globs and verify commands are relative to that repository's root, and the orchestrator dispatches with --repo set to that checkout.
- The mirrors are never edited by hand. Any mirror re-sync or GitHub archive is a G-approved publishing step; plan it as such.
- docs/development/MASTER_PLAN.md is the old plan of record (Goal 1 App 6.5, Goal 2 Hub and App v7). Put an M00 task that, after G approves this plan, archives it under .plan/archive/ and rewrites the plan-of-record and role sections of the workspace AGENTS.md and CLAUDE.md to point at .plan/, keeping every safety, storage, legal and build rule. That ends the governance conflict between the Codex-lead model (MASTER_PLAN.md) and the Claude-manager model (AGENTS.md, CLAUDE.md).
- Interface with the App plan: this plan owns the Hub protocol and sync profile; name the profile and version App v7 targets, and the milestone at which it is stable.
