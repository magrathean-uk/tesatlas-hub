## RESULT INV-hub-api
status: done
summary: Hub HTTP surface (about 20 routes), protocol profiles (hub-http-v1 1.2.0 and 1.3.0 served; hub-sync-v1 1.3.0 to 1.5.0 all "candidate"), TypeScript SDK and compute were read. No builds or tests were run.
summary: The main defects are documentation drift. The Home Assistant client pins a retired profile (hub-http-v1@1.0.0), and the v7 design doc says "Not implemented" for a profile already served.
summary: The frozen mirror teslatlas-protocol differs from hub/protocol in 123 entries and carries retired profile versions in compatibility/.
summary: Full detail is in /Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-api/notes.md (56 lines).
changes: /Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-api/notes.md (new; written via a Bash heredoc because the Write tool is disabled in this session). No repository files touched.
verification: clean-development doctor: pass, 5 WARN for unexpected dot-folders in ~ (report only).
verification: Grep/Read of hub/src/api/server.rs 901-954, 2302-2359; hub/src/api/protocol.rs 1-60; discovery.rs:24; docs/guides/api.md 1-30; sdk-typescript/package.json 1-40: pass.
verification: rg -o on profile.json statuses, ls of hub/protocol/profiles: pass.
verification: diff -rq hub/protocol teslatlas-protocol: 123 differing entries (mirror differs from hub).
verification: 6 shell commands used of 15; no builds, tests, npm, cargo, network, VPS or 1Password.
risks: HA may fail discovery against the current Hub because it pins hub-http-v1@1.0.0 (inferred; HA tests not run).
risks: Consumers may read "candidate" hub-sync-v1 profiles as unsupported while server tests use 1.3.0 fixtures as live.
risks: Mirror drift breaks the workspace "frozen mirror" rule; the unexplained compatibility/ directory is the likely cause (inferred).
questions_for_g: Which hub-sync-v1 version is live? Recommend reading the discovery and manifest builders (hub/src/api/server/discovery.rs, hub_sync_v1.rs) before any profile is promoted or retired.
questions_for_g: Should teslatlas-protocol/compatibility/ exist in the frozen mirror? Recommend deciding this before the mirror is next synced.

### Findings

1. exists
- Routes: hub/src/api/server.rs:901-954 (healthz; pairing claim; device rotate and revoke; vehicles, current, drives, positions, charges and samples; sync signing-keys, prepared-artefacts, changes-since, manifest and noop; packs by sha256; internal fleet-telemetry POST at 954 and 979). Discovery path at server.rs:515.
- Auth: server.rs:2302-2305, 2308, 2351-2359 (bearer), 1785-1794 (rotate), 478-526 (local bearer file and loopback gate), 788 (mirror routes need paired bearer). Guide: hub/docs/guides/api.md:18-28.
- Protocol Rust module: hub/src/api/protocol.rs:24-60 (PROTOCOL_NAME "teslatlas-sync", versions, SQLite app ids, cursor prefix). Handlers: hub/src/api/server/hub_sync_v1.rs, device_revoke.rs, discovery.rs.
- Protocol package: hub/protocol/ (VERSION 2026.36.2). Profiles: hub-http-v1 1.2.0, 1.3.0; hub-sync-v1 1.3.0 (99 files), 1.4.0, 1.5.0 (26 files); receiver-v1 1.0.0. OpenAPI documents under each served or candidate version.
- Conformance: hub/protocol/conformance/{hub_sync.py, hub_sync_14.py, hub_sync_15.py, hub_native_evidence.py, run}.
- SDK: hub/sdk-typescript/ (package.json; src/index.ts, src/node.ts, src/hub/validate.ts, src/generated/hub-protocol.ts and hub-validators.{js,d.ts}; tests/unit/*.ts; scripts/build.mjs, check-pack.mjs).
- Compute: hub/compute/ (Cargo.toml, src/{lib,raster,cleaner}.rs, tests/golden.rs, regressions.rs).
- Docs: hub/docs/guides/api.md (200 lines); hub/docs/development/v7/hub-http-v1-profile.md.
- Consumers: teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:1, :48; app/teslatlas-core/ and app/vendor/teslatlas-compute/.
- Mirrors: /Users/owner/dev/source/teslatlas-service/teslatlas-{protocol,compute,sdk-typescript,home-assistant,edge,sdk-swift}/.

2. works
- Route table: Grep of server.rs 901-954.
- Protocol constants: Read protocol.rs 1-60.
- Discovery pins hub-http-v1@1.3.0: discovery.rs:24.
- Profile statuses: rg -o on profile.json (hub-http-v1 1.2.0 and 1.3.0 "served"; hub-sync-v1 1.3.0, 1.4.0, 1.5.0 "candidate").
- SDK version and private flag: Read sdk-typescript/package.json 1-40.
- No TODO, FIXME, XXX, HACK, unimplemented! or todo! in hub/src/api (rg count 0).
- Mirror divergence: `diff -rq hub/protocol teslatlas-protocol` shows 123 differing lines.

3. broken
- None confirmed. Nothing was run that could fail.
- Likely defect (inferred, not run): the HA client's profile pin no longer matches the Hub's discovery (see 5.3).

4. dead candidates
- hub-sync-v1 1.4.0 and 1.5.0: `rg -l "hub-sync-v1/1\.[45]\.0" hub/src hub/scripts hub/tests hub/protocol/conformance` returns only hub/protocol/conformance/hub_sync_14.py, hub_sync_15.py and hub/scripts/name-policy/pins.json. Not referenced from hub/src. Inferred: not served.
- hub-http-v1 1.0.0 and 1.1.0: absent from hub/protocol/profiles. Survive only in the HA bundle (1.0.0) and in teslatlas-protocol/compatibility/ (1.0.0, 1.1.0, 1.2.0).
- Archive trees: hub/docs/development/archive/ and sdk-typescript/docs/development/archive/ (stale records; not counted).

5. contradictions
- 5.1 hub/docs/development/v7/hub-http-v1-profile.md:3 says "Not implemented" (dated 2026-10-08) and targets 1.2.0. Profiles 1.2.0 and 1.3.0 are served, and discovery names 1.3.0 (discovery.rs:24). The doc is stale.
- 5.2 hub/docs/guides/api.md:13-16 says 1.0.0 and 1.1.0 are no longer in the protocol package. teslatlas-protocol/compatibility/ still holds 1.0.0, 1.1.0 and 1.2.0.
- 5.3 teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:48 pins hub-http-v1@1.0.0. api.md:15-16 says 1.0.0 is retired and discovery names 1.3.0.
- 5.4 hub/protocol/profiles/hub-sync-v1/{1.3.0,1.4.0,1.5.0}/profile.json say "candidate", yet 1.3.0 fixtures drive live server tests (hub/src/api/server/tests.rs:1457-1692).
- 5.5 Workspace AGENTS.md calls teslatlas-protocol a frozen mirror of hub/ directories. The 123-line diff shows it is not a byte-level mirror.

6. open questions
- Which hub-sync-v1 version is emitted in discovery and manifests? Settle with: rg "hub-sync-v1|profile" over hub/src/api/server/discovery.rs and hub_sync_v1.rs, then read the manifest builder.
- Does the HA handshake accept hub-http-v1@1.3.0? Settle with: read current_hub_client.py handshake and tests/integration/test_current_hub_client.py.
- Do hub-http-v1/1.3.0/openapi.json paths match server.rs:901-954? Settle with a read-only JSON path comparison.
- What is teslatlas-protocol/compatibility/ and which hub commit does the mirror track? Settle with: git -C teslatlas-protocol log -1 and ls compatibility.
- Is there any inbound WebSocket or RPC route? None seen in server.rs. Settle with: rg "WebSocketUpgrade|upgrade\(" hub/src/api.
- Owner and fleet API route tables are not enumerated. Settle with: rg "\.route\(" hub/src/api/owner_api hub/src/api/fleet_api.rs.
- The SDK validator generator is not located. Settle with: rg "hub-validators" hub/sdk-typescript/scripts.
- Neighbouring area (one line): hub/src/collection/tesla_stream* is the outbound Tesla stream client, not an inbound WebSocket. Not verified.
