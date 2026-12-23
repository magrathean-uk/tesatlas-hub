# Hub assessment (ASSESS-hub-v2)

Verification: read all 15 `INV-*/result.md` under `.plan/work/` (app, dead, deps, docs, goal2-parts, ha, history, hub-api, hub-auth, hub-core, hub-data, lab, layout, ops, tests). INV-tests has no findings body (summary only; no test claims used). Hub checkout is `hub/` at 734fc0a. Nothing was built or run by any slice; "works" means read or counted, not executed. Untagged claims have two or more slices behind them.

## What exists

- Hub is one AGPL-3.0 root package `teslatlas-hub` 2026.36.2, edition 2024, rust-version 1.98; workspace members are `["compute"]` only (`hub/Cargo.toml:2-14`). Lib `src/lib.rs`, bin `src/application/main.rs`, sole feature `interop-fixture`.
- 434 Rust files, about 375k lines under `hub/src`, mostly split test modules; domains api, application, auth, collection, geo, import, platform, runtime, storage, sync (`hub/docs/architecture/source-layout.md:9-20`). 1,687 tracked files (INV-hub-core, INV-hub-data).
- Storage: SQLite (rusqlite bundled, `hub/Cargo.toml:51`); one schema floor, SCHEMA_VERSION 78 (`hub/src/storage/db.rs:63`, `hub/src/storage/db/schema_floor.sql`). PostgreSQL is a read-only import source only (`hub/src/import/source_db/source.rs:36`). No MQTT crate (`hub/Cargo.toml:33-84`).
- API: about 20 axum routes, bearer auth, loopback gate (`hub/src/api/server.rs:901-954`, `:2302-2359`, `:478-526`). Discovery at `hub/src/api/server.rs:515`.
- Profiles: hub-http-v1 1.2.0 and 1.3.0 "served"; hub-sync-v1 1.3.0, 1.4.0, 1.5.0 all "candidate"; receiver-v1 1.0.0 "served" (`hub/protocol/profiles/*/*/profile.json`). Protocol package VERSION 2026.36.2 (`hub/protocol/`).
- Auth: legacy Owner API state machine (`hub/src/auth/legacy_auth/`, 10.7k lines), credential manager (`hub/src/auth/credentials.rs`), Fleet holder (`hub/src/auth/fleet_credentials.rs`), TeslaMate key and token envelope (`hub/src/auth/legacy_owner_credentials.rs`, `source_token_envelope.rs`), flock process guard (`hub/src/platform/user_lifetime_lock.rs:94-145`), collector lease (`hub/src/storage/db/maintenance.rs:866-944`).
- Import: `hub/src/import/source_db/` (about 40 files); migration CLI `hub/src/application/main/migration.rs`.
- Satellites: `hub/compute/` (Apache-2.0, no deps, 1,802 lines), `hub/sdk-typescript/` (private package), `hub/protocol/` (Python conformance, uv.lock). Ops: `hub/compose.yaml:4-61`, `hub/Dockerfile`, `hub/packaging/linux/teslatlas-hub.service`; no `.github/workflows` (`hub/.github/`).
- Consumers: Home Assistant `teslatlas-home-assistant/custom_components/teslatlas_hub/` (HTTP profile only, no MQTT or TeslaMate code); App core carries Hub-era migrations v24/v25 (`app/teslatlas-core/src/.../migrations.rs:489-494`, single-source INV-app).
- Plan of record: `docs/development/MASTER_PLAN.md` (588 lines); Goal 2 section `:337`, authorisations `:436-467`, work table `:494-511`.
- Programme state: Goal 2 paused by M2P-250 (`MASTER_PLAN.md:466`, 8 Nov). Parts E, K, S, M accepted into the lab integration candidate, not a hub commit (INV-goal2-parts, INV-lab: lab `v7/G2-4/M2-prep/integration/`). V1 not accepted; V2 waits for V1.

## What works

All "works" below are read or counted only; no build, test or gate was run by a slice except where stated.
- Legacy collector default: `CollectorProvider::Legacy` and `LegacyAuthConfig.enabled = true` (`hub/src/runtime/config.rs:645-648`, `:1085-1091`; test `hub/src/runtime/config/tests.rs:226`).
- Store opens at 78 only; floor collapsed in one commit 02df571 (`hub/src/storage/db/migrations.rs:3-27`, `store_opening.rs:3`).
- Source reader is PostgreSQL, REPEATABLE READ READ ONLY (`hub/src/import/source_db/source.rs:36`, `:191`).
- Served profile ids: sync 1.3.0 and http 1.3.0 (`hub/src/api/server.rs:101`, `:106`); 1.4.0 selector accepted (`hub/src/api/server/hub_sync_v1.rs:12`, `:217`).
- HA routes the client calls all exist in the router (`hub/src/api/server.rs:901-946`; `current_hub_client.py:332-500`). Route presence only.
- Layout gate passed: `python3 scripts/verify-repository-layout.py` (1,687 files) (INV-hub-data; the one command a slice actually ran in hub besides `cargo metadata --locked --no-deps` exit 0 in `hub/`, INV-dead).
- Marker scan: 0 TODO, FIXME, todo!, unimplemented! in `hub/src`, tests, examples, compute (rg, INV-hub-core, INV-hub-api, INV-hub-data).
- HA bundle checksums pass (`teslatlas-home-assistant/.../profile/hub-http-v1/1.0.0/SHA256SUMS`, INV-ha). Packaging scripts pass `sh -n` (`hub/packaging/`, INV-ops).
- `scripts/dev/run.sh` refuses frozen mirror and excluded viewer with exit 2 (`scripts/dev/run.sh:15-23`).
- Toolchain pins agree at 1.98.1 (`hub/compute/rust-toolchain.toml:2`, `app/rust-toolchain.toml:2`, `teslatlas-compute/rust-toolchain.toml:2`).

## What is broken

No slice ran a build or suite, so nothing is confirmed failing at runtime. Confirmed static defects:
- HA pins retired profile: `PROFILE_ID = "hub-http-v1@1.0.0"` (`teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:48`, sent at `:350`); Hub serves 1.2.0 and 1.3.0 only (`hub/protocol/profiles/hub-http-v1/`). Handshake outcome untested (inferred risk).
- HA compat hash mismatch: `teslatlas-home-assistant/compatibility/hub.json:5` records `b80d940e...`, but the bundled `profile.json` hashes to `5b939b06...`. Cause unknown.
- HA `test_receipt_paths` in `compatibility/hub.json` point at moved files (now under `docs/development/archive/`) (single-source INV-ha).
- Stale comments cite hub-http-v1@1.2.0 while 1.3.0 is served (`hub/src/api/public_query.rs:29,194,204,295,371`).
- `hub/docs/development/v7/hub-http-v1-profile.md:3` says "Not implemented" for a profile that is served (single-source INV-hub-api).
- App: `Scripts/check-source-rules.sh:387` references missing `Scripts/repair-localizations.py` (single-source INV-app).
- V1 round 7 blocked, tree did not compile on 6 Nov (lab passover line 514, single-source INV-lab); V1 not hub-side but gates G2-4.
- Plan scaffold `.plan/STATE.md:10`, `.plan/milestones/M00-foundation.md:24,27` hold unfilled template placeholders.

## Dead candidates

- hub-sync-v1 1.4.0 and 1.5.0: referenced only by `hub/protocol/conformance/hub_sync_14.py`, `hub_sync_15.py`, `hub/scripts/name-policy/pins.json`; 1.4.0 selector exists in `hub_sync_v1.rs:12` so 1.4.0 is not dead; 1.5.0 is declared, not served (`hub/protocol/docs/reference/verification.md:22`).
- hub-http-v1 1.0.0 and 1.1.0: no directory in `hub/protocol/profiles/`; survive in `teslatlas-protocol/compatibility/` and the HA bundle.
- Frozen mirrors `teslatlas-compute/`, `teslatlas-protocol/`, `teslatlas-sdk-typescript/`: not Cargo-consumed by hub or app (hub uses `hub/compute`, `hub/Cargo.toml:34`; app uses `app/vendor/teslatlas-compute`, `app/teslatlas-core/Cargo.toml:42`).
- Retired `teslatlas-edge/`, `teslatlas-sdk-swift/`; excluded `teslatlas-viewer/`: still on disk, still named by `scripts/clone-children.sh:16-22`, `AGENTS.md:22-23`, `README.md:16-17`.
- Empty or stray umbrella entries, untracked and not ignored: `src/`, `sites/`, `child-local-files/`, `.codex/`, directory `provenance-manifest.json/` (real file `hub/provenance-manifest.json`) (INV-layout, INV-dead, INV-history).
- `.plan/` scaffold: unreferenced from docs, scripts, README; conflicts with `AGENTS.md:7` (INV-docs, INV-goal2-parts, INV-history).
- `hub/docs/superpowers/plans/` (dated 2026-09-08/09, "Historical plan - do not dispatch"); `hub/docs/development/archive/`; `ideas/` (marked historical `ideas/README.md:3-5`).
- `scripts/dev/storage.sh`: referenced only by `docs/development/assessments/2026-09-25-code-review.md` (callers outside repo unchecked).
- Root `.clean-development.json` lists viewer and mirror build dirs (inferred stale).
- Lab leftovers (single-source INV-lab, INV-goal2-parts): 128 `.before-*` files in `M2-prep`, 155 backup files in `independence/cleanroom`, `travel/return.sh` after the return (<travel-date>).
- No hub module has zero references; legacy-named modules (`legacy_auth`, `legacy_owner_credentials`) are heavily used, not dead (INV-hub-core).
- `hub/.ruff_cache/` is git-ignored (see Spot-check), not a repo defect.

## Old plan versus reality

- Plan `MASTER_PLAN.md:386` says the Cargo workspace holds protocol and sdk-typescript; reality is `compute` only (`hub/Cargo.toml:13-14`; `hub/AGENTS.md:20-21` says "becomes", so pending).
- Plan `:341` says App path-depends on frozen `../../teslatlas-compute`; reality is the vendored copy (`app/teslatlas-core/Cargo.toml:41-42`).
- Plan `:428` says travel lab returned on <travel-date>; the applied record says <travel-date> (INV-lab; memory agrees with the record).
- Plan `:392` says viewer checkout removed after the archive push; `teslatlas-viewer/` exists at 4fe7019. Edge is described archived (`MASTER_PLAN.md:362`) but is still a checkout.
- 12 October first managed refresh (`MASTER_PLAN.md:448`): no receipt in the plan; row `:461` (7 Nov) still reserves the source stop. Inferred: it did not run (single reading across INV-hub-auth, INV-ops).
- Schema "migration chain" in older plans is gone: one floor at 78 (`hub/src/storage/db/migrations.rs:3-27`).
- Status cells cite five hub shas (`215b56b`, `f269f66`, `734fc0a`, `a3c39fa`, `74e4e77`); only G2-2 and G2-4 cite HEAD (`MASTER_PLAN.md:27` makes the rest stale). `MASTER_PLAN.md:3` says "Updated 2026-10-09" yet holds rows to 8 Nov.
- Passover `~/Desktop/TESLATLAS-DEV.md` (`AGENTS.md:10`) is missing; likely copy `~/dev/machine/records/teslatlas/desktop-passover.before-20261106.md` (inferred; INV-history).
- `ideas/PLAN.md` is app-only and predates the Hub decisions at `MASTER_PLAN.md:349-399`.

## Contradictions

- Refresh owner, four statements: resident collector sole owner (`hub/docs/architecture/security-model.md:19`; `hub/docs/guides/fleet-setup.md:156-157`); TeslaMate remains owner (`MASTER_PLAN.md:447`, `:468`); never two owners (`:371`, `:372`); Hub "reads the source token ... refreshes it automatically" and "Run only one" (`hub/docs/guides/collection-paths.md:37-42`); header "Hub owns one encrypted TeslaMate pair" (`hub/src/auth/credentials.rs:3`). `MASTER_PLAN.md:448` authorises a first managed refresh, against the undated standing limit at `:468`.
- Sync profile served: 1.3.0 advertised (`hub/src/api/server.rs:101`) but 1.4.0 accepted (`hub_sync_v1.rs:12`, `:217`); all three are "candidate" in `profile.json`, yet 1.3.0 fixtures drive live server tests (`hub/src/api/server/tests.rs:1457-1692`); `protocol/docs/reference/hub-sync.md` calls 1.4.0 served in places (single-source INV-hub-data).
- `hub/docs/guides/api.md:13-16` says 1.0.0 and 1.1.0 left the protocol package; HA still pins 1.0.0 (`current_hub_client.py:48`) and the mirror still holds them.
- Governance: Codex lead (`MASTER_PLAN.md:16-18`) versus Claude manager (`MASTER_PLAN.md:21`, `:339`; `AGENTS.md` "Roles and engines"; `CLAUDE.md`). Plan wins on process per `AGENTS.md:3-4` but does not list superseded lines.
- Pause records: M2P-208 (lab passover line 538, 7 Nov) versus M2P-250 (`MASTER_PLAN.md:466`, 8 Nov); M2P-250 has no lab ruling; `MASTER_PLAN.md:580` (S3) still says "resumed the same evening".
- Backup: <open security finding>
- Frozen mirror rule (`AGENTS.md:19-22`) versus drift: protocol 123, compute about 10, sdk-typescript about 148 `diff -rq` entries (raw, includes mirror-only tooling); `teslatlas-protocol/compatibility/` has no hub counterpart.
- Rust version: `hub/Cargo.toml:5` "1.98" versus `hub/compute/Cargo.toml` "1.98.1"; `AGENTS.md:87` "1.98.1 only" versus extra installed toolchains (INV-deps).
- `AGENTS.md:7` (no plan files in repos) versus tracked `.plan/` and `AGENTS.md:122-123`.
- Docs naming and version drift: `clean-development` 0.6.0 (`ENVIRONMENT.md:13,25`) versus runtime 0.6.6; Teslatlas versus Tesatlas strings (`MASTER_PLAN.md`, `README.md`).
- Release state: `app/README.md:74-79` (6.0.1 draft) versus `app/docs/releases/README.md:3-10` (6.1 WAITING_FOR_REVIEW) versus pbxproj 6.6 (single-source INV-app).

## Risks

- Token revoke: the legacy collector is the default (`hub/src/runtime/config.rs:645-648`, `:1085-1091`) and a refresh token is single-use (`hub/docs/guides/collection-paths.md:42`). The only guards found are Hub-internal (flock, collector lease) plus a migration "handover gate" that requires a settled source (`hub/src/import/source_db/importer.rs:1075`, `hub/src/application/main/control.rs:230`). No runtime check that TeslaMate is stopped was found; `MASTER_PLAN.md:372` requires prompting the user. Treat as unguarded until a reader confirms (not read in full: `hub/src/application/main/migration.rs`, `hub/src/collection/collector/authentication.rs:1100-1180`).
- Legacy and Fleet refresh fences are separate until G2-4 M2 (`MASTER_PLAN.md:413`); TeslaMate-named identifiers remain (`hub/src/runtime/legacy_names.rs`).
- HA breakage against current Hub is likely but untested (`current_hub_client.py:48`); HA suite not run at 5e39828.
- Programme: no product source integrated; V1 blocked; owned jobs after M2P-250 not verified stopped; mem-watchdog pid 17633 still running (INV-lab, INV-goal2-parts); heavy-build lock holder unknown.
- Hub build and test health unmeasured (no slice ran cargo); licence and advisory posture of full lock trees unverified; no deny or audit config in `hub/` (INV-deps).
- Where Hub runs today is not recorded in docs (INV-ops). No CI exists (`hub/.github/`); by policy no CI is allowed.
- Wrong role model on resume: missing passover plus the Codex/Claude conflict above. clean-development lifecycle registration failure at session start is not reproduced by doctor (INV-docs, INV-layout, INV-tests); machine-level, owner call.
- Malformed or non-done slices: none; all 15 are status done. INV-tests carries no findings body.

## Suggested module ownership map

Globs do not overlap. Hub rows are a split of `hub/**`; the catch-all row takes only what the others do not name. Owner role is a suggestion (inferred).

| Module | Paths | Owner | Depends on | Verification |
|---|---|---|---|---|
| hub-auth | `hub/src/auth/**`, `hub/src/platform/user_lifetime_lock.rs` | codex | hub-storage, hub-collection | `scripts/dev/run.sh hub cargo check` then focused tests (build not run by any slice) |
| hub-collection | `hub/src/collection/**` | codex | hub-auth, hub-storage | `scripts/dev/run.sh hub cargo check` |
| hub-storage | `hub/src/storage/**` | codex | none | `scripts/dev/run.sh hub cargo check` |
| hub-import | `hub/src/import/**`, `hub/src/application/main/migration.rs` | codex | hub-storage | `scripts/dev/run.sh hub cargo check` |
| hub-api-sync | `hub/src/api/**`, `hub/src/sync/**`, `hub/src/geo/**` | codex | hub-storage, hub-protocol | `scripts/dev/run.sh hub cargo check` |
| hub-runtime-app | `hub/src/runtime/**`, `hub/src/application/**` (except `main/migration.rs`), `hub/src/platform/**` (except `user_lifetime_lock.rs`), `hub/src/lib.rs`, `hub/build.rs`, `hub/source_identity.rs`, `hub/Cargo.*` | codex | all hub src | `scripts/dev/run.sh hub cargo check` |
| hub-tests | `hub/tests/**`, `hub/examples/**`, `hub/fixtures/**` | terra | hub src | full suite once per round, at night (`AGENTS.md` working rules) |
| hub-protocol | `hub/protocol/**` | codex | hub-api-sync | `hub/protocol/conformance/run` (not run) |
| hub-sdk-ts | `hub/sdk-typescript/**` | terra | hub-protocol | `hub/sdk-typescript` `npm` scripts in `package.json` (not run) |
| hub-compute | `hub/compute/**` | terra | none | `cargo test` in `hub/compute` (not run) |
| hub-ops | `hub/packaging/**`, `hub/Dockerfile`, `hub/compose.yaml`, `hub/macos/**`, `hub/scripts/**`, `hub/tools/**`, `hub/.github/**` | terra | hub-runtime-app | `python3 scripts/verify-repository-layout.py` (ran, pass), `hub/scripts/test-docker-packaging.sh` (not run) |
| hub-docs-legal | `hub/docs/**`, `hub/*.md`, `hub/LICENSE*`, `hub/NOTICE`, `hub/REUSE.toml`, `hub/provenance-manifest.json`, `hub/CITATION.cff` | terra | none | layout gate; legal files owner-controlled |
| home-assistant | `teslatlas-home-assistant/**` | terra | hub-protocol | `scripts/dev/run.sh teslatlas-home-assistant uv run --locked pytest` (not run) |
| app | `app/**` | codex | hub-protocol (v24/v25 migrations) | written only by the App session; `tesatlas-cargo` skill |
| umbrella | `docs/**`, `scripts/**`, `ideas/**`, `.plan/**`, root `*.md`, `build-env.sh` | terra | none | `bash -n scripts/dev/*.sh` (ran, pass) |
| frozen or retired | `teslatlas-compute/**`, `teslatlas-protocol/**`, `teslatlas-sdk-typescript/**`, `teslatlas-edge/**`, `teslatlas-sdk-swift/**`, `teslatlas-viewer/**` | none | none | never edited |

## Spot-check

Claims checked: 17 of about 110 (about 15 percent). Five corrections, all applied above.
- `hub/Cargo.toml:13-14` workspace members: confirmed.
- Discovery pins 1.3.0 at `discovery.rs:24`: corrected. That line is a doc comment; the pin is `HUB_HTTP_PROFILE_ID` and `HUB_SYNC_PROFILE_ID` at `hub/src/api/server.rs:101,106`.
- HA pin `current_hub_client.py:48`: confirmed.
- Legacy defaults `config.rs:645-648`, `:1085-1091`: confirmed.
- SCHEMA_VERSION and MIN_STORE_VERSION 78: confirmed.
- Profile statuses (http 1.2.0/1.3.0 served, sync candidate): confirmed, receiver-v1 also served.
- `credentials.rs:3` header: confirmed.
- `MASTER_PLAN.md:372,448,461,466,468` and the standing limits line: confirmed.
- `collection-paths.md:37-42`, `security-model.md:19`: confirmed.
- `public_query.rs` 1.2.0 comments: confirmed (5 hits).
- HA hash mismatch (`b80d940e` versus `5b939b06`): confirmed.
- `hub_sync_v1.rs:12,217` 1.4.0 selector: confirmed.
- `hub/.ruff_cache/` "not ignored" (INV-hub-core): corrected. `git -C hub status --short --ignored` lists it as ignored (`!!`); the ignore source is not in `hub/.gitignore`.
- `hub/docs/development/PLAN.md` open question (INV-hub-core): corrected, the file exists.
- "No guard against Hub refreshing while TeslaMate runs" (INV-hub-auth): corrected to a partial. A migration handover gate exists (`importer.rs:1075`, `control.rs:230`); no runtime TeslaMate-stopped check found.
- Mirror diff counts: corrected. Reproduced protocol 123 (INV-dead said 85), compute 10 (said 9), sdk-typescript 148 (said 147); the counts vary with method, so only direction (drift) is used.
- `scripts/dev` and `hub/Cargo.toml` counts for non-hub claims (empty root dirs, run.sh exit 2): not re-checked, taken from INV-layout and INV-docs, which agree.
