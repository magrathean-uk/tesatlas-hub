# CHK-M05-T02 check of the five M05 interface sheets

Hub `fdf932b`, read with git only. Sheets in `$TESLATLAS_LAB/v7/independence/cleanroom/sheets/`. Criteria: M05-T02 and M05-T03 blocks of `.plan/milestones/M05-independence.md`; scope from `M05-T01/gap-list.md` with the `CHK-M05-T01/check.md` corrections. No code is quoted here: path:line and names only.

Supporting files in this directory: `evidence.md` (checker method, counts, triage), `nocode_check.py` (independent checker, does not reuse `sheetcheck.py`), `nocode-<area>.json` (raw hits), `area-b.md`, `area-d.md`, `area-e.md`, `area-11.md`, `area-13.md` (per-sheet completeness, design-choice and notes-claim detail; item numbers below are cross-referenced as "aX.n"). Per-sheet completeness checks ran in fresh Sonnet subagents from `subbrief.md`; key claims (d1, d2, 11-1, 11-8, the 13 notes claims, b notes claims) were re-verified here.

## Verdicts

| Sheet | Verdict | Fix items | Checker hits after triage (runs 6+, literals 12+, SQL 5+) |
|---|---|---|---|
| b-cli-config.md | fix-needed | 12 | 0 / 1 / 0 |
| d-rust-residue.md | fix-needed | 11 | 0 / 0 / 0 |
| e-stored-names.md | fix-needed | 12 | 0 / 0 / 0 |
| 11-latest-position.md | fix-needed | 13 | 3 / 4 / 0 (same three messages) |
| 13-sync-pack.md | fix-needed | 16 | 8 (+4 comment paraphrase) / 19 / 0 |

Raw checker counts (before triage) runs/literals/SQL: b 0/3/0, d 0/4/0, e 4/11/0, 11 14/15/0, 13 18/38/0; SQL-shaped lines 0 in all five. Most raw hits are hub file paths, comma runs between kept names, test module paths and generic English phrases (see `evidence.md`). The writer's 8-token checker could not see the real ones: they are 6 to 7-token runs or single literals.

## 1. No-code checker (task 1)

Expected 0 everywhere; not met for b, 11 and 13 (items listed under each sheet below as "chk").

## 2. Fix items per sheet

### b-cli-config.md - fix-needed
1. Line 66, 123 | says alias entries take the review date the milestones file gives for `G2-9`; `scripts/name-policy/milestones.json` has no `G2-9` review date | state the real rule (review date mandatory per entry; add a `G2-9` date to `review_dates` so one value governs) (ab.1; `scripts/verify-name-policy.py:299-304,330-333`).
2. Line 66 | allow-entry field list omits the match field, expiry, review fields and the exact-count rule | list the required fields and the one-entry-per-occurrence rule (ab.2).
3. Line 124 | proposes alias constants in `src/runtime/legacy_names.rs` but omits that every file referencing that module must be listed under the allow file's references, which is growth | add (ab.3).
4. Lines 62, 113 | the new both-tables refusal, if a new `ConfigError` variant naming the former table, breaks the exhaustive name-free display test `every_reachable_error_display_omits_the_source_project_name` | specify the variant, its name-free display, and the test update (ab.4; `src/runtime/config.rs:2262-2345`).
5. Lines 126-143, 150 | only `milestones.json` is flagged as outside M05-T05's file list; the config alias also needs `src/runtime/config.rs`, `src/runtime/config/tests/n1.rs`, `MAIN/n1_cli_report_tests.rs` and two guides | list them; M05-T05's file list must widen (ab.5; `.plan/milestones/M05-independence.md:66`).
6. Lines 31, 136 | accepted top-level keys omit `pairing`; config line ranges too narrow | add `pairing` and the import-source validation ranges (ab.6; `src/runtime/config.rs:70,2036,1756-1772,1867-1934,2115-2125`).
7. Lines 114-115 | config error table imprecise and incomplete (binding faults use the generic invalid variant; empty vs whitespace key; partial URL/key configuration missing) | correct per ab.7 (`src/runtime/config.rs:1758,1760,1767,1910,2115-2119,2244`).
8. Line 57 | `sourceSchemaRecognised` described as boolean; it is true, false or null by outcome, and `MAIN/source_check.rs` is absent from section 5 | state the three-way rule and add the file rows (ab.8; `src/application/main/source_check.rs:47-126`).
9. Lines 109, 134 | `migrate` refusal gate when the schema flag is false is missing from section 5 and the error table | add (ab.9; `src/application/main/dispatch.rs:276-288`).
10. Lines 61-62 | alias warning wording only "suggested"; verb detection method unstated | pin exact wording; detect the verb positionally after global options (the macOS app passes `--config` first) (ab.10; `MAC/.../HubController.swift:3473`, `n1_cli_report_tests.rs:225-228`).
11. Lines 62, 77-78 | "exactly one warning on load" has no emission point; `HubConfig::load_with_digest` runs several times per process | name the emission point (binary after load) and the callers including the launch-agent path (ab.11; `dispatch.rs:292,607`, `src/platform/macos_launch_agent.rs:473`).
12. chk, line 123 | verbatim 23-character verifier message literal from `scripts/verify-name-policy.py` | reword or add to Kept names.

### d-rust-residue.md - fix-needed
1. Lines 46, 78 | says recovery bundles carry the earlier report key; bundles are a binary envelope of key bytes, only saved CLI report JSON can carry it and nothing deserialises a report in production | restate D3 scope (ad.1; `src/auth/credential_recovery.rs:93-104,42-54`).
2. Lines 44, 100 | D1 option (b) "delete the parity report with the parity module" breaks production: `direct.rs` and `fragments.rs` import the evidence types from that module | delete only the report type, constructor, refusal method and importer method (ad.2; `src/import/source_db/direct.rs:39`, `fragments.rs:31`).
3. Lines 77, 110-111 | under D1 (b) two tests change, and the frozen-digest test covers `PARITY_PRESERVED_KEY` | state consequences for both tests and the constant (ad.3; `parity.rs:356-395`, `legacy_names.rs:37-44,121-130`).
4. Lines 28-29, 60-73 | omits the report's refusal method `require_all_source_db_fields`, its error type, and the ledger/denominator constants and counter keys | add to Kept names and Inputs/Errors (ad.4).
5. Lines 45, 72, 113 | D2 lookup under-specified (directory form exclusive, no mode check there; password-file form checks regular file and permissions; panic paths) | specify (ad.5; `IMP/direct/tests.rs:60-101`).
6. Line 86 | helper line range 60-80 | 60-101 (ad.6).
7. Lines 3-4, 48 | envelope allow entry covers one line with two hits, not two lines | correct (ad.7; `src/auth/source_token_envelope.rs:3`).
8. Line 47 | D4 says the source is owner of the credential pair; Hub owns it | reword (ad.8; `src/auth/credentials.rs:3`).
9. Lines 37-40 vs 51-54 | "one place, one allow entry" contradicts D1 (a) (two entries) and D2's fallback (keeps a third) | make the goal and rule 1 consistent (ad.9).
10. Line 48, Kept names 12 | `ENV` called decrypt-only; it also exports an encrypt function used by `src/application/main/control.rs:168` | correct (ad.10; `src/auth/source_token_envelope.rs:51`).
11. Lines 96-103 | no ordering note against (e), which edits the same recovery file and allow file | add serial order (ad.11; `src/auth/credential_recovery.rs:101,752`).

### e-stored-names.md - fix-needed
1. Lines 41, 90-91, 97 | rule 2 order and error set wrong: replacement first settles an interrupted replacement, which can raise further errors | correct order and error set (ae.1).
2. Lines 27, 67-75 | `load_key` is crate-visible, not public; `load_key_for_tokens_with` and `select_stored_legacy_key_read_only` missing | correct and add (ae.2; `LOC:216,260,451`).
3. Lines 42, 52 | guard-consultation counts for removal (1) and restore (2) unstated; pinned by `p3bf4_the_admitted_legacy_entry_settles_the_interrupted_replacement` | add rule and test (ae.3; `src/collection/collector/tests/write_guard_f3.rs:856`).
4. Lines 40, 44, 104 | key file also holds Hub-generated own-login keys, so every Legacy install has the earlier name | widen the compatibility statement (ae.4).
5. Line 46 | marker effects omit Start and Restart refusals and resume reuse | add (ae.5; `HubController.swift:4329,4356,3655-3658`).
6. Lines 45, 54, 100 | presence check follows links (dangling link is not pending); completion removal throws on a missing name | two-name removal must tolerate a missing name; restate link rule (ae.6; `HubController.swift:3061,5416,5564`).
7. Line 107 | claims Swift marker and Rust test literals have no allow entries; 13 such entries exist | correct and list the entries to remove (ae.7).
8. Lines 133-136 | overlap table omits M02-T08 (`HubController.swift` and test files) | add (ae.8; `.plan/milestones/M02-token-guard.md` T08).
9. Line 148 | `credential_recovery_report_reads_the_earlier_key` proves the report-field alias, not file portability | re-label; add a portability test (ae.9).
10. Line 149 | `examples/interop_fixture.rs` given as a test name | name `physical_v3_public_fixture_is_fixed_to_loopback_21445_and_513_chunks` (ae.10; example lines 146, 198).
11. Line 99 | new ambiguous-names error must join the exhaustive name-free display test in LOC | add (ae.11; `LOC:829-900`).
12. Line 8 | "three key-file names" | two names, one temp prefix, one marker (ae.12).

### 11-latest-position.md - fix-needed
1. Lines 340-341 | `c6_st_i28_schema_constants`, `c6_st_i26_imported_untouched` under module `vehicle_identity_tidy` | module is `b3_c6_i2` (`src/storage/db/tests.rs:60-61`).
2. Lines 185-188 | reader error list omits `SnapshotConnectionAbortTimedOut`, `SnapshotConnectionTaskFailed`; lists `Cell`, never raised here | correct (a11.2).
3. Lines 113, 300 | source scan also forbids two further raw-query calls; scan range 716-763 | add (a11.3).
4. Line 123 | password-directory check undefined and misattributed to diagnostics | define the rule; it is the event-log module's directory validation (a11.4; `src/runtime/development_event_log.rs:280`).
5. Line 125 | replacing update also takes a fresh observation id (feeds the summary tie-break) | state (a11.5).
6. Lines 130-136, 221 | other readers of the position row omitted; collector snapshot uses its received time as evidence | add consumers (a11.6; `collector_state.rs:1252-1262`).
7. Line 312 | the schema-constants test pins more (exact definition line, single occurrence) | state the pins (a11.7).
8. Line 313 | re-export lines 29-31 | 29 and 31-35 (`src/lib.rs:29-35`).
9. Lines 235, 247 | car id below 1 refused (not only zero); message prefix; formatter belongs to the parent type | correct (a11.9).
10. Lines 148, 326 | "Hub tests never connect to PostgreSQL" overbroad (opt-in ignored importer tests do) | reword (a11.10).
11. Lines 220, 256 | stored keys listed in key order; `VehicleSourceMismatch`, `UnknownVehicle` missing | add (a11.11; `src/storage/db/source_key_guards.rs:6`).
12. Lines 276-277 | floor constants and refusal text unnamed (`SCHEMA_VERSION`, `MIN_STORE_VERSION`, `UnsupportedSchema`; version 0 created from the floor script) | name them (a11.12).
13. chk, lines 120, 235, 239 | four verbatim message literals not in Kept names: the store-check retry warning and worker-stopped line (`src/collection/source_db_current.rs:201`), and the two config binding messages (`src/runtime/config.rs:1760,1768`) | add them to Kept names as public output text (they are user-visible) or reword if not to be kept.

### 13-sync-pack.md - fix-needed
1. Lines 1162-1177 | hub SQL copy given as 251 lines | 253 (protocol file 251).
2. Lines 605-606 | 2.0/2.1 charges said to get drive-style coordinate checks; the full-snapshot validator checks none | correct (a13.2).
3. Lines 624-626 | typed-delta rules described as legacy plus relaxations; they are a strict subset | list the delta rules explicitly (a13.3).
4. Line 973 | 2.1 `car_settings` column order wrong | correct order per a13.4.
5. Lines 679-682, 941-946 | existing 2.2 packs are re-verified against the writer's exact stored table text; the prose tables cannot reproduce it, so a rewrite would reject every pack on disk | either give a complete per-column constraint, order and table-creation inventory sufficient for a byte-equivalent normalised DDL, or (recommended) let the clean writer read the published frozen `PRO/physical-delta-pack-v1.sql` and any published 2.2 DDL as an allowed input, recorded as a manager decision (a13.5).
6. Lines 1005-1034 | callers wrong or missing (`ensure_full_snapshot_capacity` has no production caller; `available_bytes`, `signed_manifest`) | correct (a13.6; `IMP/fragments.rs:332`, `IMP/importer.rs:1593`).
7. Lines 549, 1052 | writers' own reserve overflow returns `TooManyRows`, not `CapacityOverflow` | correct (a13.7).
8. Lines 1043-1070 | error table has no message column; display texts are public and would change silently | add message texts as Kept names, or state that wording may change (then a U design choice) (a13.8).
9. Lines 416-419 | `merge_newer`, `into_car` named without rules | specify newest-wins merge and model fill rules (a13.9).
10. Lines 997-999, 1076-1083 | legacy row types and `ProjectionCarSettings` persisted as JSON in the store and spool; serde names are persisted | add to Persisted (a13.10).
11. Lines 1088-1097, 1178-1185 | `grafana_url` carrier list incomplete; claim that name-policy files mention it is wrong | add `IMP/reader/v2_rows.rs:298`, `IMP/schema.rs:453`, `IMP/parity.rs:105`, `SYN/updates_delivery.rs:562,784-798`; drop the policy claim (a13.11).
12. Lines 1029-1030 | crate-visible `connection` accessor on `VerifiedPhysicalPackSqlite` missing | add (a13.12; `HPK/physical_row_scan.rs:39`).
13. chk, lines 1124-1134 | 11 pinned SHA-256 literals copied verbatim from `src/sync/hub_pack.rs` (values verified correct) | list them in Kept names as pinned interoperability constants, or drop them and specify the contract texts they hash (a manager ruling either way).
14. chk, lines 522-523 | 8 staging file-kind names (owned temp-file names) not in Kept names | add to Kept names (stored names).
15. chk, lines 670, 731-738 | 6 to 7-token runs of published contract and profile prose (`PRO/physical-delta-pack-v1-contract.json:22,24`, `PRO/profile.json:11`) | reword, or cite the contract field by name.
16. chk (info stream), lines 516, 565, 566, 570 | close paraphrase of doc comments (`HPK/validation_helpers.rs:207`, `HPK/vehicle_identity.rs:52,54,101`) | reword.

## 3. Design choices beyond behaviour at `fdf932b`

U = user-visible, P = persisted data, O = owner-protected file. Rules not listed are test-only or restate current behaviour.

| Sheet | Line | Rule | Flags |
|---|---|---|---|
| b | 61 | hidden former verb `teslamate-check` accepted as alias of `source-check`, with a stderr deprecation warning | U |
| b | 62 | former config table `teslamate` accepted as alias of `import_source`, with a warning | U |
| b | 62, 113 | refusal when both tables are present (new error) | U |
| b | 61-62 | warning wording and order | U |
| b | 66, 123 | `deprecated-alias` class enabled with authority and `G2-9` expiry in `milestones.json`; new allow entries | policy growth (needs `--accept-growth` with reason); not O |
| d | 44 | D1 (a) keep wire key plus test, or (b) delete the report | none |
| d | 45 | D2 neutral credential directory name first, current as fallback | none (lab harness layout) |
| d | 46 | D3 alias read-only via a hand-written deserialiser; both keys refused | none (wire bytes unchanged) |
| d | 49, 103 | D6 reword a doc comment in `src/collection/fake_tesla.rs` and remove or lower its whole-file allow entry `cleanroom-protected-owner-file` (expiry `G2-5`) | O |
| e | 50 | rename current and previous key files, temp prefix and handover marker to neutral names | P |
| e | 51 | reads try neutral then earlier name; read-only paths never rename | P |
| e | 52 | migrating rename on first mutating operation; same-bytes duplicate removed; differing bytes refused with a new error | P, U |
| e | 53 | neutral-only writes; removal deletes both names | P |
| e | 54 | marker read under both names, dual write, ordered removal, neutral wins | P |
| e | 55 | compatibility removal one release later; migration at every admitted start | P, U |
| e | 59 | downgrade refuses the legacy collector start; release-note duty; no reverse rename | U, P |
| e | 99 | new ambiguous-names error variant | U |
| 11 | - | none beyond current behaviour | none |
| 13 | 1155-1156 | no stored value may contain the source project's name (new rule; values checked are clean) | possible P |
| 13 | 1043-1070 | if the sheet leaves error wording free (item 8) | U if adopted |

## 4. Contradictions in `M05-T02/notes.md`

| Claim | Result | Evidence |
|---|---|---|
| (b) former flag already a hidden alias with one-line warning | CONFIRMED | `src/application/main/cli.rs:422,533,640,659-680` |
| (b) former config table fails with a hint (`UnknownTopLevelField`) | CONFIRMED | `src/runtime/config.rs:2042,2199` |
| (b) `milestones.json` missing from M05-T05 list; class not enabled, no authority; `G2-9` restricted to the class; growth reason needed | CONFIRMED, nuance: no `G2-9` review date exists | `.plan/milestones/M05-independence.md:66`; `scripts/verify-name-policy.py:267-270,293-304,330-333,356,448` |
| (b) `unknown_subcommand_names_source_check` asserts the former verb is refused | CONFIRMED | `src/application/main/n1_cli_report_tests.rs:138-152` |
| (d) parity report has no production caller; persisted label rests on the frozen class | CONFIRMED | `src/import/source_db/importer.rs:110-111` (definition only); allow entry `serialized-parity_preserved_key-parity` |
| (d) fake vehicle API file is a whole-file owner-protected allow entry until G2-5 | CONFIRMED | `scripts/name-policy/allow.json` entry `cleanroom-protected-owner-file`; not in `docs/legal/owner-controlled-files.sha256` |
| (e) no Rust code reads the handover marker | CONFIRMED | marker literal only under `macos/` |
| (e) bundles carry key bytes, not file names | CONFIRMED | `src/auth/credential_recovery.rs:42-54,586-630` |
| (e) `examples/interop_fixture.rs:198` names the key file; not in gap list | CONFIRMED | `examples/interop_fixture.rs:198` |
| 11 single floor at 78, no stepwise migrations; below-floor refused | CONFIRMED | `src/storage/db.rs:63`; `store_opening.rs:3-23`; `migrations.rs:3-28` |
| 11 record-type constant in the mirror file; `c6_st_i28_schema_constants` reads it by path | CONFIRMED | `src/collection/source_db_current.rs:25`; `src/storage/db/tests/vehicle_identity_tidy.rs:1944,2048-2071` |
| 11 per-loop key check, stop on unmatched key | CONFIRMED | `src/collection/source_db_current.rs:194-199` |
| 11 summary signature has seven arguments | CONFIRMED | `src/collection/current_state.rs:222-230` |
| 11 C11-interface paths and names stale | CONFIRMED | include at `src/import/source_db/reader.rs:84` |
| 11 all five r3 findings target the windowed redesign | CONFIRMED | hub reader has no window, pre-check or index logic |
| 13 `global_settings.grafana_url` at protocol SQL 14, hub copy 16, catalogue 48 | CONFIRMED | those lines |
| 13 hub SQL copy has two extra leading comment lines, statements identical | CONFIRMED | diff of the two files at `fdf932b` |
| 13 second extra line "names the source project" | REFUTED | it names the Teslatlas protocol profile and contract file, not the source project (`src/import/source_db/physical_delta_pack_v1.sql:2`) |
| 13 real 1.4.0 writer is `physical_delta_pack.rs`, not in gap-list paths | CONFIRMED | `src/import/source_db/physical_delta_pack.rs:28` |

## 5. Hand-off conditions

None of the five sheets should go to a clean writer yet. After fixes, rerun `nocode_check.py` (6-token runs, 12-character literals, 5-token SQL windows) and the writer's fence-word scan. Sheet 13 item 5 needs a manager decision before it can be fixed.
