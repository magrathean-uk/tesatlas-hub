# Assessment v2 - Teslatlas service workspace

Basis: 12 INV slices (INV-tests read from its output.md, see Risks). Paths are relative to /Users/owner/dev/source/teslatlas-service. "single-source" = one slice only. Slice output is evidence, not truth; corrections are in "## Spot-check".

## What exists
- Umbrella repo (head 8962c85, no tags, origin magrathean-uk/teslatlas-workspace): tracked docs/ (266 files), ideas/ (46), scripts/ (8: clone-children.sh, scripts/dev/{env,run,run-worktree,storage,with-heavy-build-lock,test-app-swift}.sh, supervise-command.py), .plan/, README/AGENTS/CLAUDE/CONTRIBUTING/SECURITY, build-env.sh, .clean-development.json (INV-layout, INV-history).
- Dot-folders tracked: .claude (3 hookify rules, skills), .grok (lsp.json, 3 skills), .impeccable, .superpowers (INV-layout).
- Product checkouts, git-ignored by the umbrella: app 401b79c7; hub 734fc0a; teslatlas-home-assistant 5e39828; mirrors teslatlas-compute 41eba50, teslatlas-protocol 306116c, teslatlas-sdk-typescript 3255225; retired teslatlas-edge fcfe98f, teslatlas-sdk-swift 14b26e4; excluded teslatlas-viewer 4fe7019; public-docs (INV-history, INV-dead; HEADs re-checked).
- Plan of record: docs/development/MASTER_PLAN.md (588 lines): Goal 1 App 6.5, Goal 2 Hub/App v7; Authorisations :436-467; work table :498-510 (INV-history).
- Hub (hub/Cargo.toml:2-22): one AGPL-3.0-only package teslatlas-hub 2026.36.2, edition 2024, lib + one bin (src/application/main.rs) + feature `interop-fixture`; workspace member `compute` only (:13-14). 434 Rust files, about 375k lines under hub/src, mostly split test modules; domains api, application, auth, collection, geo, import, platform, runtime, storage, sync (INV-hub-core).
- Hub storage: SQLite catalogue (rusqlite in 90 files); tokio_postgres only in src/import/source_db as read-only import (hub/docs/architecture/security-model.md:20). Integrations: Tesla auth, owner, Fleet and streaming hosts, Nominatim; no MQTT crate (INV-hub-core).
- Hub API: about 20 routes at hub/src/api/server.rs:901-954 (healthz, readyz, discovery, pairing, device rotate/revoke, vehicles, drives, charges, sync/*, packs, internal telemetry POST); bearer auth (INV-hub-api). Protocol package hub/protocol (profiles hub-http-v1 1.2.0, 1.3.0 "served"; hub-sync-v1 1.3.0-1.5.0 "candidate"; receiver-v1 1.0.0); SDK hub/sdk-typescript; compute hub/compute (1,802 lines, no deps, Apache-2.0).
- App: Xcode project plus teslatlas-core Rust crate with C FFI (app/teslatlas-core/src/c_ffi.rs), vendored teslatlas-compute (app/teslatlas-core/Cargo.toml:41-42), app/deny.toml (bans axum and reqwest), 22 git tags; pbxproj MARKETING_VERSION 6.6 (INV-app, INV-deps).
- HA component custom_components/teslatlas_hub 2026.36.2, local_poll, Hub HTTP only, no MQTT or TeslaMate code (teslatlas-home-assistant/AGENTS.md:13); 15 test modules plus tests/integration (INV-ha).
- Runtime packaging in hub/: compose.yaml (read-only, cap_drop ALL, loopback 127.0.0.1:8443), digest-pinned Dockerfile, hardened systemd unit hub/packaging/linux/teslatlas-hub.service (INV-ops). Where the Hub runs today is not recorded (INV-ops).
- Verification tooling: no product-owned CI; app/.pre-commit-config.yaml (gitleaks etc.); hub/scripts (audit-dependencies.sh, test_*.py); lab gates under /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/tools (INV-tests, single-source for the lab tool list).
- Lab (outside git): /Volumes/4TB/dev/lab/teslatlas-v7 with locks/, mirrors/, v7/ (28 entries), build-receipts/ (20), runs/; mem-watchdog pid 17633 running (INV-lab).

## What works
- scripts/dev/run.sh refuses frozen mirrors and excluded viewer with exit 2; bash -n passes on all scripts (INV-layout, INV-docs).
- Product names in scripts/dev/run.sh:15-23 match docs/development/ENVIRONMENT.md (INV-layout).
- Toolchain pins agree at 1.98.1: app/rust-toolchain.toml, hub/compute/rust-toolchain.toml, teslatlas-compute/rust-toolchain.toml (INV-deps).
- cargo metadata --locked --no-deps exits 0 in hub/ and teslatlas-compute/ (not a build) (INV-dead, single-source).
- Hub has 0 TODO, FIXME, todo!, unimplemented! in Rust (re-run, confirmed) (INV-hub-core).
- Every Hub route the HA client calls exists (server.rs:901-946); route presence only, not executed (INV-ha).
- HA version 2026.36.2 and floor 2026.8.3 agree across manifest, pyproject, hacs.json, compose.yaml; profile SHA256SUMS verify (INV-ha, single-source).
- App at 401b79c7 is clean; four header copies identical (INV-app, single-source).
- Hub packaging shell scripts pass sh -n (INV-ops). cargo-deny 0.19.9 and cargo-audit 0.22.2 installed (INV-deps).
- clean-development doctor: core checks ok, runtime 0.6.6 (all slices). No suite, build or lint has been run by any slice: pass/fail health of hub, app, HA and SDK is unmeasured.

## What is broken
- Empty untracked, un-ignored root stubs: src/ (empty api/ application/ collection/ runtime/ storage/), sites/, child-local-files/, .codex/, and provenance-manifest.json as a directory (real file hub/provenance-manifest.json) (INV-layout; re-checked: 0 files each).
- teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:48 pins hub-http-v1@1.0.0, which hub/docs/guides/api.md:13-16 calls retired; the Hub profiles dir has only 1.2.0 and 1.3.0. Likely handshake failure against the current Hub (inferred, tests not run) (INV-hub-api, INV-ha).
- teslatlas-home-assistant/compatibility/hub.json: test_receipt_paths point at files moved under archive/; recorded profile sha256 b80d940e... differs from sha256 of the bundled profile.json (5b939b06...). The same b80d940e constant is also in current_hub_client.py, so it may be a deliberate pin (INV-ha, single-source).
- app/Scripts/check-source-rules.sh:387 references app/Scripts/repair-localizations.py, which does not exist (confirmed); gate behaviour not read (INV-app, single-source).
- app/.pre-commit-config.yaml actionlint and zizmor hooks have no product workflows to match (only vendored app/vendor/rustsec-advisory-db/.github/workflows exist) (INV-tests).
- hub/scripts/verify-repository-layout.py reported failing on main (about 670 errors) in docs/development/assessments/2026-09-25-code-review.md:100-102; current state unchecked (INV-tests, single-source).
- ~/Desktop/TESLATLAS-DEV.md, cited by AGENTS.md:10, is missing (confirmed); probable copy ~/dev/machine/records/teslatlas/desktop-passover.before-20261106.md (inferred) (INV-history).
- Lab: PASSOVER 20261102 section 7 cites a non-existent travel path; V1 not accepted (round 7 blocked 6 Nov, round 9 review unconsumed) (INV-lab, single-source).
- Session hook reports clean-development lifecycle registration failure; doctor does not reproduce it, so registration is unverified (all slices).

## Dead candidates
- Retired teslatlas-edge, teslatlas-sdk-swift and excluded teslatlas-viewer: on disk, no hub or app import found; still named in scripts/clone-children.sh:16-22, scripts/dev/run.sh, README.md, AGENTS.md (INV-dead).
- Frozen mirrors teslatlas-compute (9 differing entries vs hub/compute), teslatlas-protocol (about 122), teslatlas-sdk-typescript (147): not Cargo-consumed from the umbrella (INV-dead, INV-deps).
- teslatlas-protocol/compatibility/ (1.0.0, 1.1.0, 1.2.0 plus hub.json, manifest.json), absent from hub/protocol (INV-hub-api).
- hub-sync-v1 1.4.0 and 1.5.0 profiles: not referenced under hub/src (confirmed), only conformance scripts and hub/scripts/name-policy/pins.json (INV-hub-api).
- Root stubs src/, sites/, child-local-files/, .codex/, provenance-manifest.json/; .impeccable has 0 references (INV-layout).
- Root .clean-development.json lists viewer and mirror build/dep dirs (inferred stale) (INV-layout, single-source).
- docs/development/assessments/2026-09-25-code-review.md and decisions/2026-09-25-owner-qa.md: unreferenced; docs/development/archive/ historical by design; ideas/ marked historical (ideas/README.md:3-5) (INV-docs, INV-history).
- scripts/dev/storage.sh: referenced only by the 2026-09-25 review (INV-docs, single-source).
- hub/.ruff_cache (ignored, confirmed), docs/superpowers/plans/ "Historical plan - do not dispatch" (INV-hub-core). app: 392 of 750 Swift files with no basename reference, weak heuristic (INV-app).
- Lab: <travel records>, mem-watchdog.py .bak files, empty locks/tcq (inferred) (INV-lab).

## Old plan versus reality
- MASTER_PLAN.md:3 says "Updated 2026-10-09" but rows run to 2026-11-08 (:466); rule at :27 makes most status cells stale (INV-history, INV-docs).
- Goal 2 was paused 8 Nov by M2P-250 (MASTER_PLAN.md:466, commit a135127); the checkpoint names cleanup only, no next step. S3 milestone (:580) says "resumed the same evening" and is not updated (INV-lab, INV-history).
- Goal 2 accepted: Parts E, K, S (28 Oct handover), Part M (M2P-95, 1 Nov). Not accepted: V1. No product source admitted (INV-lab, single-source).
- :386 says the Cargo workspace holds protocol/ and sdk-typescript/; hub/Cargo.toml:13-14 lists compute only (INV-dead, INV-hub-core).
- :341 says the App path-depends on frozen ../../teslatlas-compute; app/teslatlas-core/Cargo.toml:41-42 uses ../vendor/teslatlas-compute (confirmed) (INV-docs).
- :392 says the viewer checkout is removed after the archive push and the three mirrors archived; viewer, mirrors and edge still exist. GitHub state unchecked (INV-dead, INV-history).
- Cited commits all exist (git cat-file): hub 215b56b, f269f66, e3e1b75, e73ce37, 734fc0a; app 00bd28b8 and others (INV-history, INV-ops).

## Contradictions
- Governance: MASTER_PLAN.md:16-18 (7 Nov, M2P-209/213: one Codex gpt-6.1-sol lead, sole dispatcher) supersedes :21 and :339 (Claude Opus manager, five Sonnet lanes); AGENTS.md "Roles and engines" and CLAUDE.md still describe the Claude manager; the line-18 heading "Owner restores orchestration" reads misleadingly but names the Codex lead (INV-docs, INV-history, INV-ops).
- Refresh owner: hub/docs/architecture/security-model.md:19 (Hub collector sole owner) vs MASTER_PLAN.md:468 (TeslaMate stays owner), :372 (never two), :448 (first managed refresh authorised); current owner unrecorded (INV-ops, single-source).
- Backup: <open security finding>
- Release state: app/README.md:74-79 (6.0.1 draft) vs app/docs/releases/README.md:3-10 and v6.1-ios.md:7-8 (6.1 (32) WAITING_FOR_REVIEW) vs pbxproj 6.6 with no 6.6 doc (INV-app, single-source).
- App README says Hub removed; app/teslatlas-core/src/migrations.rs:489-494 carries Hub schema (INV-app, single-source).
- hub/docs/development/v7/hub-http-v1-profile.md:3 "Not implemented" vs 1.2.0 and 1.3.0 "served"; profiles marked "candidate" but hub-sync-v1 1.3.0 fixtures drive live server tests (hub/src/api/server/tests.rs:1457-1692) (INV-hub-api).
- "Frozen mirror, never edit" vs measured drift in all three mirrors (INV-deps, INV-hub-api, INV-dead).
- Lab return: ENVIRONMENT.md and MASTER_PLAN.md:425,428,457 say <travel-date>; the lab record says <travel-date> (INV-layout, INV-lab).
- clean-development version: 0.6.0 in ENVIRONMENT.md:13,25, run.sh:48, env.sh:4; 0.6.1 in AGENTS.md:111; runtime 0.6.6 (INV-docs, INV-layout).
- hub/CLAUDE.md is tracked in the hub repo (confirmed) but docs/development/BOOTSTRAP.md:19 says untracked (INV-docs, single-source).
- "rustup 1.98.1 only" (AGENTS.md:87) vs extra toolchains 1.88.0, 1.89.0, 1.94.1 and stable (INV-deps, single-source). hub/Cargo.toml:5 rust-version 1.98 vs 1.98.1 in compute (confirmed).
- Naming Tesatlas vs Teslatlas mixed across README, MASTER_PLAN, App paths and bundle IDs; rename completion unrecorded (INV-docs, INV-app).
- .plan/ is tracked although AGENTS.md says no plan files in repositories (INV-docs, INV-history). Umbrella tracks more than AGENTS.md lists (INV-history).
- Lab: M2P-208 (passover, 7 Nov) vs M2P-250 (plan, 8 Nov) unlinked; M2P-250 has no cleanup record (INV-lab, single-source).

## Risks
- Wrong role model applied to the next session: AGENTS.md/CLAUDE.md (Claude manager) vs MASTER_PLAN.md:16-18 (Codex lead). Settle before any dispatch (INV-docs, INV-history).
- Home Assistant is "parked but must keep working" yet pins a retired profile; no HA test result exists (INV-hub-api, INV-ha).
- Health of all products unmeasured: no slice ran a suite; hub layout gate was failing at 2026-09-25 (INV-tests).
- Untracked, un-ignored stubs and ~/Desktop passover missing risk accidental commit or loss (INV-history).
- Pause hygiene: mem-watchdog pid 17633 still running, heavy-build lock holder unknown, M2P-250 cleanup unrecorded (INV-lab).
- Hub deployment location, refresh owner and token-backup encryption unknown or open (INV-ops).
- Licence and advisory posture only checked on direct hub deps; cargo deny and audit never run (INV-deps).
- clean-development registration unverified; machine warnings (unrelated machine items) are outside this project (all slices).
- Slice quality: INV-tests result.md has an empty Findings placeholder (content only in INV-tests/output.md); INV-lab read an unusable worktree for hub; several slices capped rg or ran partial reads, so "unreferenced" is unsettled.
- Open questions carried: viewer/mirror GitHub archive state; whether Hub 734fc0a is still HEAD of the deployed line; HA handshake against 1.3.0; hub-sync-v1 version actually emitted.

## Suggested module ownership map
Roles: terra = fast control work; codex = gpt-6.1-sol writes and reviews. Commands go through scripts/dev/run.sh; heavy runs wait for the night window.
| Module | Paths (globs) | Owner | Depends on | Verification |
|---|---|---|---|---|
| umbrella-docs | docs/**, ideas/**, *.md (root), .claude/**, .grok/**, .impeccable/**, .superpowers/** | terra | none | rg link loop; unknown |
| plan-state | .plan/** | orchestrator only | none | none |
| umbrella-scripts | scripts/**, build-env.sh, .clean-development.json, .gitignore | terra | none | bash -n scripts/dev/*.sh scripts/clone-children.sh |
| hub-core | hub/src/**, hub/tests/**, hub/examples/**, hub/build.rs, hub/source_identity.rs, hub/Cargo.toml, hub/Cargo.lock | codex | hub-compute | scripts/dev/run.sh hub cargo check |
| hub-compute | hub/compute/** | codex | none | scripts/dev/run.sh hub cargo test -p teslatlas-compute (inferred) |
| hub-protocol | hub/protocol/** | codex | hub-core | hub/protocol/conformance/run (not run) |
| hub-sdk-ts | hub/sdk-typescript/** | terra | hub-protocol | npm run verify (hub/sdk-typescript/package.json:82) |
| hub-ops | hub/packaging/**, hub/Dockerfile, hub/compose.yaml, hub/scripts/**, hub/docs/**, hub/.github/**, hub/provenance-manifest.json | terra | hub-core | hub/scripts/test-docker-packaging.sh (not run) |
| app-core | app/teslatlas-core/** | codex | app-vendor | app/Scripts/check-rust-dependencies.sh (not run) |
| app-vendor | app/vendor/** | none (vendored, do not edit) | none | none |
| app-swift | app/Teslatlas/**, app/Teslatlas.xcodeproj/**, app/Scripts/**, app/docs/** | codex | app-core | scripts/dev/test-app-swift.sh |
| home-assistant | teslatlas-home-assistant/** | terra | hub-api | scripts/dev/run.sh teslatlas-home-assistant uv run --locked pytest |
| frozen-mirrors | teslatlas-compute/**, teslatlas-protocol/**, teslatlas-sdk-typescript/** | none (never edit) | none | none |
| retired-excluded | teslatlas-edge/**, teslatlas-sdk-swift/**, teslatlas-viewer/** | none | none | none |
| root-stubs | src/**, sites/**, child-local-files/**, .codex/**, provenance-manifest.json/** | none (owner decision) | none | find -type f (0 files) |
Not in repo: lab /Volumes/4TB/dev/lab/teslatlas-v7/** (orchestrator and codex only). App paths beyond those listed (test dirs, other roots) are unmapped; INV-app did not list them.

## Spot-check
23 claims opened or re-run (above 10 percent of about 190 distinct claims). Corrections applied in the body: 4.
- hub/Cargo.toml members only compute (:13-14), rust-version 1.98 vs compute 1.98.1: confirmed.
- HA pin hub-http-v1@1.0.0 at current_hub_client.py:48 (and :350): confirmed.
- discovery.rs:24 "pins hub-http-v1@1.3.0": CORRECTED, it is a doc comment about the committed profile, not proof of the emitted version; the emitted version stays an open question.
- app/Scripts/repair-localizations.py missing, referenced at check-source-rules.sh:387: confirmed.
- app MARKETING_VERSION 6.6 (4 targets; 8 at 1.0): confirmed, refined.
- src/, sites/, child-local-files/, .codex/, provenance-manifest.json/ hold 0 files: confirmed.
- ~/Desktop/TESLATLAS-DEV.md missing; records/teslatlas/desktop-passover.before-20261106.md exists: confirmed.
- "No .github/workflows in any product" (INV-tests): CORRECTED, one exists in vendored app/vendor/rustsec-advisory-db/.github/workflows; no product-owned workflows.
- Nine product HEADs: confirmed.
- MASTER_PLAN.md:3 stale date, :16-18, :21, :466: confirmed; :16-18 read in full, it resolves to the Codex lead (M2P-213), which sharpens the governance contradiction.
- app/teslatlas-core/Cargo.toml:41-42 vendored compute: confirmed.
- hub/CLAUDE.md tracked vs BOOTSTRAP.md:19: confirmed; hub/.ruff_cache ignored: confirmed.
- Mirror divergence counts: CORRECTED, INV-dead said 85 and INV-hub-api 123 for teslatlas-protocol; re-run gives 122 (excluding .git, .venv, node_modules). compute 9 and sdk-typescript 147: confirmed.
- app/deny.toml bans reqwest (:38) and axum (:45): confirmed.
- Hub routes at server.rs:901-946, including /v1/device/revoke: confirmed.
- 0 TODO/FIXME/todo!/unimplemented! in hub Rust: confirmed.
- scripts/clone-children.sh:16-22 lists mirrors, edge, sdk-swift, viewer: confirmed.
- HA profile hash b80d940e vs 5b939b06: confirmed, plus new fact that b80d940e is also pinned in current_hub_client.py.
- hub-sync-v1 1.4.0/1.5.0 not referenced under hub/src: confirmed.
- INV-lab "no Hub checkout in this worktree": CORRECTED as environmental; hub exists at the live path (HEAD 734fc0a re-read).
