# M05-T01 gap list: independence audit mapped to rewrites

Status as of 8 November 2026. Read-only pass. Hub HEAD checked: fdf932b (git commands only; no builds, no git writes).

## Sources and method

- Audit: lab `v7/independence/audit-20261010.md` (hub 7f3f114). Name groups (a) to (j) and provenance areas 1 to 16. Both sets are rows here: 26 rows in total.
- Comparison: lab `v7/independence/comparison-20261010.md` (units U1 to U12, bulks C1 to C9). Clean-room items C10 (credentials) and C11 (latest position) are in lab `v7/independence/cleanroom/`.
- Hub: `/Users/owner/dev/source/teslatlas-service/hub` (not present in this worktree). Shas below are hub commits; all are ancestors of HEAD fdf932b.
- Lab: `/Volumes/4TB/dev/lab/teslatlas-v7`. Receipt paths are relative to `v7/`.

State definitions:
- accepted rewrite: admitted to hub with a clean-room proof receipt and a hub sha. Comparison verdicts (M05-T06) are not yet recorded for any area (`.plan/work/REV-M05-T03/` absent), so "accepted" means admitted with proof, not comparison-reviewed.
- open: current hub paths still carry the audited behaviour or names.
- proposed exclusion: stays unchanged, with the allow-listed exception it would rely on (ARCHITECTURE.md Conventions) and why. Where no exception matches exactly, this says so and needs G's ruling.

## Gap table

| Area | Name | State | Receipt | Hub sha | Hub paths / notes |
|---|---|---|---|---|---|
| (a) | Public contract | accepted rewrite | cleanroom/B3/B3-receipt-20261027-v3.md (C6-C2) | 0597ce3 (1.3.0 profile); 6aba8c4 (neutral keys) | 1.2.0 published profile, its generator `protocol/tools/build_hub_http_profile_12.py` and one archive note still carry the name (10 lines, 3 files). Immutable, so not rewritten. No allow-list row covers them. Source enum replacement not located by name: unconfirmed. |
| (b) | CLI, config, output text | open | none (M05-T05 not started) | 9f5e783 renamed the verb and config table | No hidden deprecated alias exists for the old verb or the old config table (no hits in src). Deprecated-alias table in `src/application/main/cli.rs:93` is empty. New config key `import_source` is in use (`src/api/server.rs:1134`). Paths M05-T05 will touch: `src/application/main/cli.rs`, `src/application/main/dispatch.rs`, `src/runtime/legacy_names.rs`, `scripts/name-policy/allow.json`. |
| (c) | Hub GUI | accepted rewrite | N1-apply/apply-report.json | 9f5e783 (91 macOS files) | No name hits in macOS sources except the handover-marker file name (row e). Mac build, hosted AppKit and screenshots are held (`held_at_apply`). Hosted Swift run on 7c1d8c3: 16 failures in 11 methods, open (B3 receipt, MAC-HELD). |
| (d) | Rust identifiers, modules, files | open | none | residue only | Residue: `src/import/source_db/parity.rs:150` (serialised key literal; parity module is a G2-4 deletion candidate); `src/import/source_db/direct/tests.rs:71` (credential file name literal); `src/auth/credential_recovery.rs:101` (old recovery key alias); comments in `src/auth/source_token_envelope.rs` (lines 3, 6, 34, 51, 271), `src/auth/credentials.rs:3`, `src/collection/fake_tesla.rs:37`. Frozen formats in `src/runtime/legacy_names.rs` are the allow-listed exception, not residue. |
| (e) | Hub-defined SQL and stored names | open | INV-goal2-parts; lab v7/G2-4/M2-prep (parts E, K, S, M) | 9f5e783 (no name hits in src/storage) | Table, CHECK and source-kind names migrated at 9f5e783. Still open: key-file names and the handover marker. Paths: `src/auth/legacy_owner_credentials.rs` (lines 27, 36, 52, 110, 363), `src/auth/credential_recovery.rs:752`, `src/auth/credentials/tests.rs:718`, `src/auth/legacy_auth/state_tests.rs:1922`, `src/collection/collector/tests/write_guard_f3.rs:848`; macOS `HubController.swift:5408`, `HubLifecycleOwnerSupport.swift:335`, handover-marker tests. Rename depends on C10 (row 8). |
| (f) | User docs | accepted rewrite | N1-apply/apply-report.json | 9f5e783 (29 docs files) | Residue is history only (changelogs, release notes). Owner-approved compatibility sentence not located: unconfirmed. |
| (g) | Developer docs and comments | accepted rewrite | N1-apply/apply-report.json | 9f5e783 (includes docs/architecture, docs/maintainers) | No hits outside the archive and history files. |
| (h) | Tests and fixtures | accepted rewrite | N1-apply/apply-report.json | 9f5e783 (fixture renamed to `fixtures/source-corpus`) | Path-name hits gone. In-crate test residue is listed under (d) and (e). `fixtures/teslamate-postgres`: not tracked at HEAD and no history in this clone; the audit listed it at 7f3f114. Unconfirmed. |
| (i) | Provenance manifest | accepted rewrite | N1-apply/apply-report.json | 9f5e783 | Class now `IMPORT-COMPATIBILITY` (2 entries). Audit calls the class rename an owner decision; G's approval is unconfirmed. Verifier scripts `scripts/verify-provenance.py` and `scripts/test-provenance.sh` changed in the same commit. |
| (j) | Legal and notices | open (owner decision) | none | 9f5e783 changed the files below | 9f5e783 touched `NOTICE`, `docs/legal/changelog.md`, `overview.md`, `provenance.md`, `trademarks.md`, `owner-controlled-files.sha256` and `provenance-manifest.json`. ARCHITECTURE and M05-T07 say legal and lock changes need G's instruction. Whether G gave it for 9f5e783 is unconfirmed. Notice mismatch (audit 10j) and non-affiliation clauses remain for G. |
| 1 | Vehicle lifecycle state machine | accepted rewrite | cleanroom/B1-receipt.md; cleanroom/B3/B3-receipt-20261027-v3.md | d71d98b (first admission); 20d350c, 54af2db, f46e0e8; chain end ad67816 | Paths: `src/runtime/lifecycle/*.rs`. Upstream-attributing comments and parity-named tests are gone (no hits). |
| 2 | Charge energy and phase heuristic | accepted rewrite | cleanroom/B1-receipt.md; B3 receipt v3 | d71d98b; 20d350c, 66a7027, c995eaa | Paths: `src/runtime/lifecycle/*.rs`, charging projection in storage. |
| 3 | Charge cost | accepted rewrite | as row 2 | as row 2 | Same C2 set. Parity-named test gone. Exact cost function location not re-checked here. |
| 4 | Geocoder address mapping | accepted rewrite | cleanroom/B3/B3-receipt-20261027-v3.md (C7) | 3af6e9d, defbcb4, 3f907bc; chain end ad67816 | Paths: `src/geo/geocoder.rs` and `src/geo/*` (C7 touched 5 files). Alias-named tests gone. |
| 5 | Collector timing, streaming, auth fuse and refresh | accepted rewrite | No receipt names f576e79 directly (B2 receipts name base d71d98b). Evidence: f576e79 commit message (P6 proof, 331 mutants, 330 killed, 1 accepted) and cleanroom/B2/consolidated/work-order-v2-20261013.md; receipt-level acceptance unconfirmed. | f576e79 (B2 P1-P5 and P3b); ad67816 (collector follow-up) | Paths: `src/collection/collector*`, `src/collection/tesla_stream*`, `src/auth/legacy_auth/*`. Commit message: R3 fixes approved by Codex and Opus; carried items stay in plan. |
| 6 | Geofences | accepted rewrite | cleanroom/B1-receipt.md; B3 receipt v3 | d71d98b (C1 rule); 08b06b8, 7826dd8 (C8) | Paths: `src/storage` (25 files in 08b06b8), `src/geo`, geofence CLI in `src/application`. Two-implementation inconsistency removed by C1/C8 rule. |
| 7 | Terrain enrichment | accepted rewrite (residue) | B3 receipt v3 (C9) | 2e6a608, d2822e6, d0d43ca, bdca6f4, 6478772, cfcc6d3; fixes bb9c08b, 61c8bff; chain end ad67816 | Residue: `src/geo/terrain.rs:27` holds a persisted dataset label that names the source's pinned version. Rename or keep is an owner-level call (comparison U12). Choice of srtm dependency also open. |
| 8 | Token import and Hub token storage | open | none for Hub storage (C10 not admitted) | none | Import-only decrypt reader `src/auth/source_token_envelope.rs` stays by design (comparison section 2). Hub-side storage open: `src/auth/legacy_owner_credentials.rs`, `src/auth/credential_recovery.rs`, `src/auth/credentials.rs`, `src/auth/crypto.rs` (C10 target). Lab candidate: parts E, K, S, M accepted, not in hub; V1 not accepted; V2 provisional (INV-goal2-parts). |
| 9 | Schema probe and admission | proposed exclusion | none | none | Exception: importer read SQL (Conventions). Paths: `src/import/source_db/schema.rs`, `schema/tests.rs`, `reader/schema.rs`. Why: catalogue of public source table, column and type names, which the importer must read. Covered only loosely by the exception (it names SQL); G to confirm or add a dated row. |
| 10 | History extraction SQL | proposed exclusion | none | none | Exception: importer read SQL (exact match). Paths: `src/import/source_db/reader/staging.rs`, `binary_rows.rs`, `v2_rows.rs`, `physical_capture.rs`. Why: read-only SELECTs over the source schema. |
| 11 | Latest position and current state | open (optional) | cleanroom/C11-spec-review-r3.json: verdict changes_needed | none | Paths: `src/import/source_db/reader/current_position.rs:27` (source read SQL; exception covers the text); `src/collection/current_state.rs` and `current_state/*.rs` (Hub summary; C6 composites accepted). Contributor-agreement overlap needs owner decision. |
| 12 | Import projection | proposed exclusion | none | none | No exact exception: read-SQL exception covers SQL text, not Rust mapping. Paths: `src/import/source_db/projection.rs` (+ tests), `fragments.rs` (+ tests), `projection_state/*`, `reader/binary_rows.rs`. Why: copies stored values, never recomputes (comparison section 2). Needs G ruling or a dated allow row. Unconfirmed: whether the projection comment that cites the upstream UI (audit 12) survives at HEAD. |
| 13 | Sync pack schema | open | none (no G2-5 commit in hub log) | none | Paths: `protocol/profiles/hub-sync-v1/1.4.0/physical-delta-pack-v1.sql` (grafana column), `physical-delta-pack-v1-contract.json`, `physical-field-catalog.json:48`; `src/import/source_db/physical_delta_pack_v1.sql:16`; `src/sync/hub_pack.rs` and `src/sync/hub_pack/*` (`sqlite_v2_2.rs`, `model.rs`, `physical_row_scan.rs`); `src/import/source_db/projection.rs:345,361`; `reader/staging.rs:786`. |
| 14 | macOS server importer and deployment identifiers | proposed exclusion | none | none | No exact exception. Deployment identifiers (container service label, image name, key variable names) are documented deployment facts that discovery matches (comparison section 2). Paths: `macos/TeslatlasHubApp/TeslatlasHubApp/SourceServerImporter.swift`, `SourceDiscovery.swift`, onboarding files and tests. Discovery matches still present (6 hits for the service label in macos/). Needs a dated allow row or G approval. |
| 15 | Write-back to source database | accepted rewrite (deletion) | none located: unconfirmed | f19224d (2026-10-19, "Remove write-back charge-cost") | No write-back hits in src at HEAD. |
| 16 | File import and dashboard SQL | accepted (no rewrite needed) | audit lab `v7/independence/audit-20261010.md` | 7f3f114 (audit basis) | Audit found no code. |

## Totals

- Accepted: 15 (name groups a, c, f, g, h, i; provenance 1 to 7, 15, 16). Row 15 is a deletion; row 16 needed no rewrite.
- Open: 7 (name groups b, d, e, j; provenance 8, 11, 13).
- Proposed exclusions: 4 (provenance 9, 10, 12, 14).
- Total: 26 rows, each area once.

## Open areas: hub paths and overlap

Overlap column names the milestone whose files are touched. M05-T03 must not run on these files while an M02, M03, M04, M06 or M07 task is open (M05-T03 acceptance text).

| Area | Paths a rewrite touches | Overlap |
|---|---|---|
| (b) CLI and config | `src/application/main/cli.rs`, `dispatch.rs`, `src/runtime/legacy_names.rs`, `scripts/name-policy/allow.json` | M02-T03 and M06-T03 (shared CLI files, serial per M05-T05). |
| (d) Rust residue | `src/import/source_db/parity.rs`, `src/import/source_db/direct/tests.rs`, `src/auth/credential_recovery.rs`, `src/auth/credentials.rs`, comments in `src/auth/source_token_envelope.rs`, `src/collection/fake_tesla.rs` | M02 (auth, credentials); M03 (import: parity, direct tests). |
| (e) Stored and key-file names | `src/auth/legacy_owner_credentials.rs`, `src/auth/credential_recovery.rs`, macOS `HubController.swift`, `HubLifecycleOwnerSupport.swift`, handover-marker tests | M02 (credentials, refresh, windows: the macOS window and controller files); M06 (recovery bundles, credential_recovery.rs). |
| (j) Legal | `NOTICE`, `docs/legal/*`, `docs/legal/owner-controlled-files.sha256`, `provenance-manifest.json`, `.github/README.md`, `.github/SECURITY.md` | None of M02 to M07. Governed by M05-T07. |
| 8 Token storage | `src/auth/legacy_owner_credentials.rs`, `credential_recovery.rs`, `credentials.rs`, `crypto.rs` | M02 (auth, credentials, refresh); M06 (recovery bundles); M03 (import reader, retained). |
| 11 Latest position | `src/import/source_db/reader/current_position.rs`, `src/collection/current_state.rs`, `current_state/*.rs` | M03 (import reader); M04 (collection); M07 (API summary: unconfirmed). |
| 13 Sync pack | protocol hub-sync-v1 1.4.0 files, `src/import/source_db/physical_delta_pack_v1.sql`, `src/sync/hub_pack*`, `projection.rs`, `staging.rs` | M03 (import staging and projection); M07 (client sync contract: unconfirmed). Pack redesign is Goal 2 G2-5, outside M01 to M08 task list. |

## Unconfirmed items

- Source enum replacement in the public contract (row a).
- Owner-approved compatibility sentence in user docs (row f).
- Whether G instructed the legal-file changes in 9f5e783 (row j).
- Whether G approved the class rename in the provenance manifest (row i).
- `fixtures/teslamate-postgres` tracking history (row h).
- Receipt for the write-back deletion f19224d (row 15).
- B2 final run results were not opened (row 5); acceptance rests on the commit message and work order.
- Exact cost function location (row 3).
- Strict name gate and provenance verifiers not re-run here.
