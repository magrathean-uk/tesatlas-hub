# CHK-M05-T01 check of M05-T01 gap-list.md

Subject: `.plan/work/M05-T01/gap-list.md`, sha256 8dda608b... confirmed unchanged (matches the brief). Hub HEAD fdf932b, read-only. This worktree has no `hub/`; the main checkout's `hub/` was used.

Verdict: corrections-needed (nine corrections, none changes a row's state or the totals).

## 1. Coverage - pass
Name groups (a)-(j) (10) and provenance areas 1-16 (16) each appear once; 26 rows. Totals 15 / 7 / 4 add up and match the row states.

## 2. Accepted rows - receipts and shas
- All hub shas cited (30 checked) resolve and are ancestors of HEAD; their file scopes contain the named areas (lifecycle in d71d98b, collector/auth in f576e79, geo in 3af6e9d/08b06b8, terrain in 2e6a608, write-back in f19224d, N1 in 9f5e783 with 91 macos and 29 docs files, as stated).
- Receipt paths exist: B1-receipt.md, B3/B3-receipt-20261027-v3.md, N1-apply/apply-report.json, C11-spec-review-r3.json, B2 work-order-v2-20261013.md, audit file.
- Every non-N1 sha in rows 1-7 is named in the B1 or B3 receipt except f576e79 (row 5) and f19224d (row 15).

## 3. Corrections (row, problem, fix)

| # | Row | Problem | Fix |
|---|---|---|---|
| C1 | (a) | States "No allow-list row covers them". `scripts/name-policy/allow.json` has frozen-archive entries for `protocol/tools/build_hub_http_profile_12.py` (5), `protocol/profiles/hub-http-v1` (4) and `protocol/docs/development` (1). All three residue files are covered. | Replace with: covered by frozen-release allow entries; nothing open. |
| C2 | (b) | `cli.rs:93` is the deprecated charge-cost `--mode` alias table (empty), not a table for the old verb or config key. | Reword: the only alias table at cli.rs:93 is for charge-cost modes; no verb or config alias exists anywhere. Conclusion (open) stands. |
| C3 | (d) overlap | Says M02 (auth, credentials) and M03 (import). Per file lists: `parity.rs`, `direct/tests.rs` are in M02-T02 (`src/import/source_db/**`) and M03-T04/T05; `credential_recovery.rs` is M06-T02 only (M02-T02 excludes it); `credentials.rs`, `source_token_envelope.rs` are M02-T02; `src/collection/fake_tesla.rs` is M04-T01 (`src/collection/**`), not listed. | Overlap: M02-T02, M03-T04/T05, M04-T01, M06-T02. |
| C4 | (e) paths | `HubLifecycleOwnerSupport.swift` does not exist under `macos/TeslatlasHubApp/TeslatlasHubApp/`; it is `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLifecycleOwnerSupport.swift:335` (also in the overlap table). The other macos hits are all under `TeslatlasHubAppTests/` (HubControllerTests 352, 368, 1272, 3669; OnboardingHubControllerTests 972, 996; OnboardingWindowControllerTests 321, 346), except `HubController.swift:5408`. | Correct the path; list the test files. |
| C5 | (e) overlap | Attributes macOS files to M02 and omits M04. `macos/**` is M04-T03 and M06-T04. `src/auth/*` files are M02-T02; `credential_recovery.rs` is M06-T02; `write_guard_f3.rs` (`src/collection/collector/tests`) is M04-T01. | Overlap: M02-T02, M04-T01, M04-T03, M06-T02, M06-T04. |
| C6 | 11 | Paths omit `src/collection/source_db_current.rs` and `source_db_current/` (the renamed current-state source module; M04-T01). Overlap lists M07 as unconfirmed, but no M07 file is touched (`src/api/public_query.rs`, `server.rs` not in the paths); M02-T02 (`src/import/source_db/**`) is missed for `current_position.rs`. | Add the two paths; overlap M02-T02, M03-T04/T05, M04-T01; drop M07. |
| C7 | 13 | Overlap leaves M07 "unconfirmed". It is confirmed: `protocol/**` is M07-T02 and `src/sync/hub_pack*` is M07-T05 (`src/sync/**`). `physical_delta_pack_v1.sql`, `projection.rs`, `reader/staging.rs` are also M02-T02 (`src/import/source_db/**`) besides M03. | Overlap M02-T02, M03-T04/T05, M07-T02, M07-T05. |
| C8 | 14 | Path list omits `macos/TeslatlasHubApp/TeslatlasHubApp/SourceDeploymentFacts.swift` (14 lines), where the deployment identifiers live and which the discovery and importer files read. "6 hits" are the compose label key (2 each in SourceDiscovery, its harness and its harness tests), not the source name; the three importer/discovery files carry zero name hits at HEAD. Overlap with M04-T03 and M06-T04 (`macos/**`) not stated. | Add the file; reword the hit claim; state overlap. |
| C9 | 5, 15 (and the INV cite in e, 8) | Row 5 cites no receipt that names f576e79. A receipt-level file exists: `cleanroom/B2/final-run-results-20261013.json` (C5 upstream review: independent; C5 tests and spec reviews: changes_needed, later fix reports). Row 15 f19224d has no receipt anywhere in the lab; the commit message is the only proof (check, clippy, 287 + 104 tests). The cite "INV-goal2-parts" has no path; it is `.plan/work/INV-goal2-parts/` in the workspace. Part directories are `G2-4/M2-prep/part-E2, part-K, part-M-r2, part-S, part-V1, part-V2, part-GUI`, not E, K, S, M exactly. | Cite the B2 results file for row 5 and say the final accepted state rests on the f576e79 message; mark row 15 "commit-message proof only"; give the INV path and the part directory names. Keep both as accepted, flagged. If G requires a receipt file per accepted row, rows 5 and 15 move to open (totals would become 13 / 9 / 4). |

## 4. Open rows - paths at HEAD
All hub paths named exist, except the one in C4. Line refs verified: `terrain.rs:27`, `cli.rs:93`, `server.rs:1134`, `current_position.rs:27`, `parity.rs:150`, `direct/tests.rs:71`, `credential_recovery.rs:101,752`, `credentials.rs:3`, `credentials/tests.rs:718`, `state_tests.rs:1922`, `legacy_owner_credentials.rs:27,36,52,110,363`, `source_token_envelope.rs:3,6,34,51,271`, `fake_tesla.rs:37`, `write_guard_f3.rs:848`, `HubController.swift:5408`. All src name residue at HEAD is exactly the files the list names plus `src/runtime/legacy_names.rs` (18, frozen, allow-listed). Row (j): `NOTICE`, `.github/README.md`, `.github/SECURITY.md` and `docs/legal/{overview,provenance,trademarks}.md` carry no name hit at HEAD; only `docs/legal/changelog.md` (5, allow-listed). Row (j) paths are therefore not name residue; the owner-decision content is the open part. Overlap for (b), (j) is right.

Correct per-file overlaps are in C3, C5, C6, C7, C8. Row 8 overlap (M02, M06, M03) is right; refine to M02-T02, M06-T02, M03-T04/T05.

## 5. Proposed exclusions vs the Conventions exception ("the importer's read SQL")
`allow.json` has no importer-read-SQL entry; none is needed because none of the files below carries the name at HEAD (src/import hits: `parity.rs` and `direct/tests.rs` only, both already allow-listed). So the exception matters for the provenance audit, not the name gate.

| Row | Match | Reason |
|---|---|---|
| 9 Schema probe | partly | `schema.rs` and its tests are a Rust catalogue and admission logic, not SQL text; `reader/schema.rs` holds the SQL. Agrees with the list. |
| 10 History SQL | exactly | `staging.rs`, `binary_rows.rs`, `v2_rows.rs`, `physical_capture.rs` are read SQL. |
| 12 Projection | not at all | Rust row mapping. `projection.rs`, `fragments.rs`, `projection_state/*` (note `reader/binary_rows.rs` listed there is SQL and belongs with row 10). The upstream-UI comment: no name hit in these files at HEAD (it may cite the UI without the name; not confirmed either way). |
| 14 macOS importer | not at all | Swift and a shell discovery script, not SQL; deployment identifiers are not covered by any Conventions exception. Name gate has no hits to allow. |

## 6. Clean-room - pass
gap-list.md quotes no code: only paths, line numbers, shas, identifiers in backticks (a config key, a class label, a fixture dir). No snippets, SQL or comments reproduced. The notes.md is the same.

## Other observations (no correction)
- N1 apply report (9f5e783 basis) shows the strict name gate exited 1 at apply time and the Mac build, hosted AppKit and screenshots held; verifiers were not re-run here (read-only, no builds), as the list says.
- Accepted rows (c), (f), (g), (h), (i) all rest on the one N1 apply report; none has a comparison verdict (M05-T06).
