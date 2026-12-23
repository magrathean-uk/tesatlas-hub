# Architecture
<!-- sol-architect owns this file. Workers read the row for their module; the orchestrator reads nothing here. -->

## System overview
- `hub` repository: one AGPL-3.0 Rust package `teslatlas-hub` (lib plus bin) with workspace member `compute`; SQLite store at one schema floor (78); axum HTTP API with bearer auth and a loopback gate; AppKit control app in `macos/`; contracts in `protocol/`; TypeScript SDK in `sdk-typescript/`.
- The Hub uses only its own Tesla login. TeslaMate's token (the source credential) stays disabled for the whole plan: the Hub never imports, stores, loads, uses or refreshes it. Live collection runs only inside short collection windows G approves in advance, enforced in code; outside a window the Hub imports read-only from TeslaMate's PostgreSQL (REPEATABLE READ READ ONLY).
- Clients read only through the API: Home Assistant (`hub-http-v1`), the TypeScript SDK and App v7 (`hub-http-v1` plus `hub-sync-v1`).
- Goal 2 parts V1 and V2 reach `hub` by copying product paths from the lab mirror under a base-hash guard (M01-T06); all new Hub work is written in hub worktrees (DEC-070, DEC-071).
- Beta host: the owner's Mac plus the `<lab-vm>` guest. One Hub collector runs at a time; TeslaMate runs unchanged and is never stopped or re-logged by this plan. No VPS step.

## Module ownership map
Paths are relative to the root of the repository in the repo column: `hub` (checkout `hub/`, public), `teslatlas-home-assistant` (public), `workspace` (this private umbrella repository). Globs do not overlap within a repository; hub-runtime-app takes only what the other hub rows do not name. A leading `/` anchors a name at the repository root (gitignore style; tooling translates it to the `:(top)` pathspec magic). "except X" removes the whole of X from the row: a gitignore encoding re-includes the parent directory first (`!docs/legal/`, then `!docs/legal/**`); a pathspec encoding uses `:(exclude)` (M00-T08, DEC-007).

| module | repo | paths | owner role | depends on | verification command |
|---|---|---|---|---|---|
| hub-protocol | hub | `protocol/**` | codex | none (contract source; M07-T01 freezes it) | `cd protocol && tools/check` |
| hub-storage | hub | `src/storage/**` | codex | none | `cargo test --locked --lib storage` |
| hub-auth | hub | `src/auth/**`, `src/platform/user_lifetime_lock.rs` | codex | hub-storage | `cargo test --locked --lib auth` |
| hub-collection | hub | `src/collection/**` | codex | hub-auth, hub-storage | `cargo test --locked --lib collection` |
| hub-import | hub | `src/import/**`, `src/application/main/migration.rs` | codex | hub-storage | `cargo test --locked --lib import` |
| hub-api-sync | hub | `src/api/**`, `src/sync/**`, `src/geo/**` | codex | hub-storage, hub-protocol | `cargo test --locked --lib api` |
| hub-runtime-app | hub | `src/runtime/**`, `src/application/**` (except `main/migration.rs`), `src/platform/**` (except `user_lifetime_lock.rs`), `src/lib.rs`, `/build.rs`, `/source_identity.rs`, `/Cargo.toml`, `/Cargo.lock` | codex | every hub src row | `cargo check --locked` |
| hub-macos | hub | `macos/**` | codex | hub-runtime-app | `scripts/test-macos-appkit-focused.sh HubServiceLifecycleTests` |
| hub-tests | hub | `tests/**`, `examples/**`, `fixtures/**` | codex | hub src | `cargo test --locked` (night window) |
| hub-sdk-ts | hub | `sdk-typescript/**` | terra | hub-protocol | `cd sdk-typescript && npm run protocol:check && npm run typecheck && npm test` |
| hub-compute | hub | `compute/**` | codex | none | `cargo test --locked -p teslatlas-compute` |
| hub-ops | hub | `packaging/**`, `/Dockerfile`, `/compose.yaml`, `scripts/**`, `tools/**`, `.github/**` (except `.github/CONTRIBUTING.md`), `/.gitleaksignore`, `/.clean-development.json`, `/.dockerignore`, `/.gitignore` | terra | hub-runtime-app | `python3 scripts/verify-repository-layout.py` |
| hub-docs | hub | `docs/**` (except `docs/legal/**`, `docs/governance/**`), `/*.md`, `/CITATION.cff`, `/provenance-manifest.json` | terra | none | `python3 scripts/verify-provenance.py` |
| hub-legal | hub | `/LICENSE`, `LICENSES/**`, `/NOTICE`, `/REUSE.toml`, `/RELEASE_SIGNING_KEY.asc`, `.github/CONTRIBUTING.md`, `docs/legal/**`, `docs/governance/**` | G only (agents propose diffs) | none | `python3 scripts/verify-provenance.py` |
| home-assistant | teslatlas-home-assistant | `**` | codex | hub-protocol | `uv run --locked pytest` |
| goal2-lab | workspace (outside git) | `$TESLATLAS_LAB/v7/**`, `$TESLATLAS_LAB/mirrors/**` | codex (writers), sol (rulings) | hub src | `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh V1` (from M01-T01) |
| umbrella | workspace | `docs/**`, `scripts/**`, `ideas/**`, root `*.md`, `build-env.sh` | terra | none | `scripts/gate.sh syntax` (from M00-T11) |
| plan | workspace | `.plan/**` | orchestrator | none | `python3 ~/.claude/skills/plan/scripts/percent.py --repo . --check` |
| out of scope | workspace | `app/**` (App plan), `langfix/**`, `teslatlas-compute/**`, `teslatlas-protocol/**`, `teslatlas-sdk-typescript/**`, `teslatlas-edge/**`, `teslatlas-sdk-swift/**`, `teslatlas-viewer/**` | none | none | never edited by this plan |

Shared files that serialise tasks (never two open tasks on them): `src/runtime/config.rs` (M02-T02, M02-T03, M06-T03), `src/application/main/cli.rs` and `dispatch.rs` (M02-T03, M05-T05, M06-T03), `macos/**` (M04-T03, M06-T04), `provenance-manifest.json` (admission tasks M01-T05, M01-T06, M05-T04).

## Interfaces
- Contract first: hub-protocol is the source of truth; hub-api-sync, SDK and Home Assistant follow it. M07-T01 (the served-set decision, recorded in DECISIONS.md) is a prerequisite of every task that touches `protocol/**`, `src/api/**`, `src/sync/**`, `sdk-typescript/**` or Home Assistant. Any later change lands in protocol, Hub, SDK and HA together with a new DECISIONS.md entry.
- Served contracts today (hub@1a5eeb8, DEC-005): `hub-http-v1@1.3.0` served (`src/api/server.rs:106`); `hub-sync-v1@1.3.0` and `1.4.0` served, `1.5.0` candidate; `hub-http-v1@1.2.0` retired as advertised revision (keys kept as 1.3.0 aliases). Discovery is `src/api/server.rs:1477`, the sync selector and signing-keys constant `src/api/server.rs:101`, the selector `src/api/server/hub_sync_v1.rs:209-223`.
- App plan dependencies (App plan `app/.plan/ARCHITECTURE.md`, "Hub plan dependencies"):

| App label | delivered by Hub milestone and DoD item | profile and version |
|---|---|---|
| H1 profile frozen | M07, "Review: H1 frozen contract for App v7" (`.plan/work/M07-T06/contract.md`) | `hub-http-v1@1.3.0` and `hub-sync-v1` at the revision M07-T01 freezes (recommended `1.4.0`, G confirms) |
| H2 Hub serves the profile | M07, "Review: H2 journey 6 on a lab Hub" (`.plan/work/M07-T07/receipt.md`) | the H1 pair, status `served` in `protocol/profiles/` |
| H3 Hub beta beside TeslaMate | M08, "Review: H3 beta window" (`.plan/work/M08-T04/receipt.md`), with the M02 guard review as its precondition | the H1 pair on the beta commit |

  Back-dependency: Hub M08 carries an external `Review:` item for App M05 (App v7 on G's iPhone against this Hub); App implementation stays in the App plan.
- Token guard and collection windows (M02-T01 sheet): credential origins are the Hub's own Legacy login and Fleet credentials only; a source credential is refused at import, config, CLI and runtime with no enabling path. A window grant carries a start, a hard expiry within a code ceiling and G as approver; state is persisted; collection stops at expiry; extension needs a new grant; outside a window the Hub stays in read-only import mode.
- Source import: read-only PostgreSQL session; a cutoff marker hands history to own collection and back to import without gaps or duplicates (M03-T04).
- Backups: one service-owned operation with two triggers, the Mac app's "Back up now" and the service schedule (M06-T03); bundle format per the Backups row of the MASTER_PLAN Decisions table.
- Own-code rule (DEC-070 rule 1): no TeslaMate source code is copied, translated or adapted into the Hub and workers do not open TeslaMate's source; its documented behaviour, database schema and public interfaces are fair inputs.

## Conventions
- Repository roots: every acceptance block names `- repo:`; its files and verify command are relative to that root and the orchestrator dispatches with `--repo` set to that checkout. Receipts, notes and review results go to the workspace `.plan/work/<task-id>/`; public repositories never receive plan files. Private evidence: raw real-Hub, drive, token-window and diagnostic evidence (logs, store dumps, positions, credential audits, screenshots, measurement traces) never goes into `.plan/work/`, a repository or a 4TB worktree; it stays on the internal drive under `~/dev/machine/records/teslatlas/hub-evidence/<task-id>/` (directory mode 0700). The `.plan/work/` receipt is then a redacted attestation: commit, verdict, aggregate figures and the sha256 and path of each raw file, with no token, VIN, coordinates or raw log lines. Lab-only tasks use repo `workspace` in place, with files under `$TESLATLAS_LAB` outside git.
- Commands: hub `cargo` commands run from the hub root in the routed environment (`~/dev/machine/env.zsh`: rustup 1.98.1, caches); the dispatcher applies nice 12 and the heavy-build lock through the hub or app slot (3 jobs and 3 test threads each; measurement runs take `all`); the full suite runs once per integration step. SDK commands run in `sdk-typescript/` on its `.node-version`. Operators may use the workspace wrappers `scripts/dev/run.sh` and `run-worktree.sh` for the same commands.
- Negative searches are written `rg -n PATTERN PATHS; test $? -eq 1`, so a search error (exit 2) fails the check.
- MASTER_PLAN means `docs/development/MASTER_PLAN.md` until M00-T07 moves it unchanged to `.plan/archive/MASTER_PLAN.md`; line references stay valid.
- Process (DEC-070, DEC-071): writers work in hub worktrees `$W/worktrees/hub/<task>` on `task/<id>-<slug>` from the integration head, one writer per file set (the task's `files:` list is its fence); Claude seats and Codex both write; other-vendor correctness review at a frozen commit, at most two rounds. Every hub task carries the own-code check: the brief states rule 1, the review lens flags code tracking another project's structure or attribution markers, and `python3 scripts/verify-name-policy.py --strict && python3 scripts/verify-provenance.py && python3 scripts/verify-own-code.py` joins its verify. Fence audits, CLS, mirrors, snapshots and grant rounds have stopped; past evidence stays as history.
- Naming: no source-project name in contracts, CLI, config, GUI, identifiers, tables, stored values, user docs or doc paths. Exceptions exist only as `scripts/name-policy/allow.json` entries with a dated row: the importer's read SQL, frozen formats in `src/runtime/legacy_names.rs`, the M05 deprecated aliases (hidden from help, warn on use, removal in BACKLOG) and one approved compatibility sentence. Plan files are private and may name it.
- Controls: each task carries only what its acceptance needs (focused tests, the own-code check); no general qualification-control runner. Two failed approaches on one target stop and go to G.
- Tests sit beside code as split test modules (`<module>/tests.rs`) plus `tests/`; a new behaviour gets a focused test whose name matches the task's verify filter. No CI by policy: the per-repository `gate.sh` scripts from M00 are the gate.
- Evidence ages: a receipt names the commit it ran on; a later change in its area invalidates it for M08 until re-run.
- Commits: conventional, pathspec only, never pushed without G; legal files and `docs/legal/owner-controlled-files.sha256` change only on G's instruction; writers classify new tracked files in `provenance-manifest.json` (hub `AGENTS.md`).
