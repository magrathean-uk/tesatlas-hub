## RESULT INV-hub-core
status: done
summary: Hub at 734fc0a is one AGPL root package (`teslatlas-hub`) with a lib, one bin and an `interop-fixture` feature; its only workspace member is `compute` (zero deps). Under `src/`: 434 Rust files, about 375k lines, mostly split test modules. Storage is a SQLite catalogue, with PostgreSQL used only as a read-only import source. Integrations are Tesla auth/owner/Fleet/streaming hosts and Nominatim; no MQTT. No TODO/FIXME/todo!/unimplemented! in Rust. Nothing built or run (brief forbids it).
summary (cont.): `clean-development doctor`, run as the session hook asked: core checks pass; warnings are outside this slice (unexpected dot-folders, misplaced cache entries incl. `claude-tasks` 2.2 GB, literal cache paths in `<other-project>` LaunchAgents). Doctor did not reproduce the session-start lifecycle registration failure, and says hook dispatch is untested.
changes: none. Notes written to /Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-core/notes.md
verification: `git -C hub log --oneline -n 5` (pass, HEAD 734fc0a); `clean-development doctor` (pass, warnings only); rg marker counts (pass, 0 in Rust; 1 false positive in docs); rg module, host and feature counts (pass); Read of Cargo.toml, compute/Cargo.toml, build.rs, AGENTS.md, source-layout.md (pass); Glob src/*.rs (pass). Build and test: not run.
risks:
- Integration host list includes test-module hits; not yet split into production and test.
- Workspace membership is ahead of the docs (AGENTS.md:20-21); no build impact today.
- Build and test health unmeasured.
questions_for_g: none for design. Doctor warnings (dot-folders, cache extras, LaunchAgent literal paths) need your call; nothing was changed.

### Findings

1. exists
- hub/Cargo.toml:2-11 - root package teslatlas-hub 2026.36.2, AGPL-3.0-only, edition 2024, rust-version 1.98.
- hub/Cargo.toml:13-14 - `[workspace] members = ["compute"]` only.
- hub/Cargo.toml:16-22 - lib `teslatlas_hub` (src/lib.rs); bin `teslatlas-hub` (src/application/main.rs).
- hub/Cargo.toml:24-31 - example `interop_fixture` (required-features `interop-fixture`); sole feature `interop-fixture`.
- hub/Cargo.toml:33-84 - deps: rusqlite bundled (:51), tokio-postgres (:63), reqwest (:48), axum (:37), tokio-tungstenite (:66); no MQTT crate.
- hub/compute/Cargo.toml - teslatlas-compute 0.1.0, Apache-2.0, no deps, unsafe forbidden; src: compute/src/{lib,cleaner,raster}.rs (1,802 lines).
- hub/src: 434 Rust files, 374,676 lines; hub/tests 3,064 lines; hub/examples 227 lines.
- hub/src domains (docs/architecture/source-layout.md:9-20): api, application, auth, collection, geo, import, platform, runtime, storage, sync.
- hub/src/application/main/cli.rs:18,123,314 - clap enums ServiceCommand, ControlCommand, CollectorCommand.
- hub/build.rs - stamps TESLATLAS_HUB_SOURCE_COMMIT; reads hub/source_identity.rs via `mod`; panics on malformed value.
- hub/src/lib.rs:18-19 - source_identity included with `#[path = "../source_identity.rs"]` (outside src/).
- Largest files: src/storage/db/import_finalization.rs 2,938; src/sync/prepared_map.rs 2,927; src/api/server.rs 2,908 (ceiling 3,000 at docs/architecture/source-layout.md:32).
- 1,687 tracked files in the hub repo (git ls-files).

2. works
- git log: HEAD 734fc0a, matches brief (`git -C hub log --oneline -n 5`).
- Workspace path dependency `compute` (hub/Cargo.toml:34) matches hub/compute/Cargo.toml (read).
- Marker scan: 0 TODO/FIXME/todo!/unimplemented! in src, tests, examples, compute (rg, Rust-only).
- Marker scan (all files): 1 hit, a docs line saying no TBD/TODO exists (docs/superpowers/plans/2026-09-09-viewer-r1-51-drive-fixture.md:172); not a marker.
- fake_tesla is cfg(test) only (hub/src/collection/mod.rs:7-9).
- interop-fixture gating: hub/src/storage/db/physical_v3_admission.rs:11,25; tests/interop_fixture.rs; tests/interop/seed.rs.
- Storage: rusqlite in 90 Rust files; tokio_postgres in 8, all under src/import/source_db (docs/architecture/security-model.md:20 says read-only PostgreSQL).
- Integrations (rg host counts across src/, test modules included): auth.tesla.com 25; auth.tesla.cn 11; owner-api.teslamotors.com 14; owner-api.vn.cloud.tesla.cn 4; fleet-api.prd.na and .prd.eu.vn.cloud.tesla.com 3 each; fleet-auth.prd.vn.cloud.tesla.com 3; streaming.vn.teslamotors.com 4; streaming.vn.cloud.tesla.cn 3; nominatim.openstreetmap.org 21.
- clean-development doctor: core checks pass (storage external, runtime 0.6.6, hooks configured, no unfinished recovery transactions).

3. broken
- none found by reading or cheap commands. Checked present: hub/source_identity.rs, hub/build.rs, hub/examples/interop_fixture.rs, hub/compute/src/lib.rs, hub/src/lib.rs.
- Not checked: whether the workspace builds or tests pass (brief forbids builds); whether the docs/superpowers/plans link target `docs/development/PLAN.md` exists in hub.

4. dead candidates
- docs/superpowers/plans/ - stale: date-prefixed 2026-09-08/09 plans; three checked carry "Historical plan - do not dispatch" (swift-x1, typescript-t7, viewer-r1-51).
- hub/.ruff_cache/ (dated 7 Oct) - Python cache in a Rust repo; not tracked (git ls-files, no match); not in .gitignore (rg 'ruff', no match). Whether git status shows it is unverified.
- Low-reference modules, not dead: sync/physical_publication (6 refs), auth/credential_recovery (4), storage/data_recovery (5), platform/macos_launch_agent (9).
- legacy_auth (54 refs) and legacy_owner_credentials (51 refs) carry "legacy" naming but are heavily used; not dead.
- No module with zero references among those checked; no abandoned TODOs.

5. contradictions
- AGENTS.md:20-21 says the repo "becomes" a workspace holding Hub, Protocol, Compute and the TypeScript client, after an Authorisations row. Cargo.toml:13-14 lists only compute, and protocol/ and sdk-typescript/ have no Cargo.toml. Consistent with a pending state, not a conflict (inferred).
- Rust version drift: root hub/Cargo.toml:5 says 1.98; hub/compute/Cargo.toml says 1.98.1. Minor.
- source-layout.md:3-5 says src/lib.rs is the only Rust file at the src root; Glob confirms it. source_identity.rs sits outside src/ (src/lib.rs:18-19). Exception, not violation.

6. open questions
- Does hub/.ruff_cache show as untracked? Settle: `git -C hub status --short --ignored`.
- Does hub/docs/development/PLAN.md exist? Settle: ls on that path.
- What does the OSS-workspace Authorisations row say (AGENTS.md:20-21)? Settle: read the workspace Authorisations file (neighbouring area, outside hub).
- Is hub/docs/legal/source-availability.md:21 (workspace member "imported with its history") accurate? Not read.
- Are legacy_auth and legacy_owner_credentials compatibility-only, with a removal plan? Settle: doc comments in hub/src/auth/mod.rs and references in docs.
- Is TeslaMate access read-only in code? Settle: rg for write statements in src/collection/source_db_current and src/import/source_db (not run).
- Neighbouring, not inventoried: .github workflows, scripts/ (47 dirs), packaging/, macos/, Dockerfile, compose.yaml, protocol/ and sdk-typescript/.
- Doctor warnings (outside slice): unexpected dot-folders in ~ and ~/dev; misplaced cache entries (claude-tasks 2.2 GB, venvs 0.7 GB); literal cache paths in <other-project> LaunchAgents. Owner decision; reported only.
