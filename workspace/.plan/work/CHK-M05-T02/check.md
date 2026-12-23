# CHK-M05-T02 round 2 check of the five M05 interface sheets (last review round, DEC-032)

Hub `fdf932b`, read with git only. Sheets in `$TESLATLAS_LAB/v7/independence/cleanroom/sheets/`, at the SHA-256 values in `INDEX.md` and `M05-T02/evidence.md` (re-hashed here, identical). Round-1 check kept as `check-r1.md`. No code is quoted: path:line and names only.

Supporting files in `r2/`: `evidence.md` (checker counts and per-hit triage), `nocode-<area>.json` (raw), `item-b.md`, `item-d.md`, `item-e.md`, `item-11.md`, `item-13a.md` (13-1..8), `item-13b.md` (13-9..16): per-item verdicts with hub evidence, produced by fresh Sonnet verifiers from `r2/subbrief.md`; the load-bearing claims (b caller list, e rule 10, 13-15 runs, 11 line 248) were re-verified here.

## Verdicts

| Sheet | Round-1 items | Fixed | Partial | Not fixed | New errors | Verdict |
|---|---:|---:|---:|---:|---:|---|
| b-cli-config.md | 12 | 11 | 1 (b-9) | 0 | 3 | fix-needed |
| d-rust-residue.md | 11 (D6 dropped) | 11 | 0 | 0 | 4 (all low) | fix-needed (wording only) |
| e-stored-names.md | 12 | 12 | 0 | 0 | 3 | fix-needed |
| 11-latest-position.md | 13 | 12 | 1 (11-7) | 0 | 4 | fix-needed |
| 13-sync-pack.md | 16 | 14 | 1 (13-15) | 0 | 6 | fix-needed; 13-5 deferred (DEC-033), part not ready |

No item regressed; every fix-log line number points at the line carrying the fix. All remaining items are bounded text edits; none needs a new design decision except STOP-13-5 (already deferred) and e item 3 (choose one of two stated options).

## 1. Checkers

- Writer's `sheetcheck.py` (8-token runs, fence scan): TOTAL 0, all five sheets.
- Own `nocode_check.py` (6-token code runs, 12+ character literals, 5-token SQL windows, SQL-shaped lines): raw b 1/2/0/0, d 0/4/0/0, e 4/14/0/0, 11 11/11/0/0, 13 11/10/0/0. Every hit triaged in `r2/evidence.md`: file paths, test module paths, comma runs left by blanked kept names, schema-version lists, generic phrases. Real hits after Kept-name and Kept-value exclusion: 0 for every sheet.
- Below-threshold copying the checker cannot see (counted as fix items): b line 130 (hub refusal prose, see b-1); 11 line 248 (full log message rebuilt from quoted fragments, see 11-5); 13 lines 801-802 (contract prose, see 13-1).

## 2. Fix items per sheet

### b-cli-config.md - fix-needed
1. Line 130 (b-9 partial) | the two `migrate` refusal displays are to be kept but neither text is pinned, and the body paraphrases hub prose at `MAIN/dispatch.rs:284,286` (6-token run at 286); the macOS test `migration_without_version_confirmation_does_not_create_hub_target` (`src/application/main/tests.rs:610-641`) asserts a substring | put both display texts in Kept names (DEC-032 item 6), reword the body, name the test.
2. Lines 66, 150, 183 | `schemaSetLabel` described as a string on success; it is null unless the pinned digest is 64 lowercase hex characters, then its first 12 characters (`MAIN/source_check.rs:35-44`; `n1_cli_report_tests.rs:133-134`) | state the null case and the existing helper test.
3. Lines 86-87, 149 | `load_with_digest` callers listed as service start, readiness, launch agent; no readiness caller exists. Non-test callers: `MAIN/dispatch.rs:607`, `src/platform/macos_launch_agent.rs:473`, and every `HubConfig::load` caller through `src/runtime/config.rs:1994` (`dispatch.rs:292,364,462,474,482,539,567`, `control.rs:394,441`, `migration.rs:204`) | correct the list; the once-per-process warning rule (line 71) must cover these paths.

### d-rust-residue.md - fix-needed (wording only)
1. Line 42 | says the source name survives only in the listed rows; the excluded protected fixture still holds it (`src/collection/fake_tesla.rs:37`) | name the excluded file in that sentence.
2. Lines 34-36, 49, 72 | under D1 (b) the fate of `SourceDbFullParityUnavailable`, `SourceDbParityCounts`, `SourceDbParityEntry` and the ledger constants is unstated while Kept names read as unconditional | state keep-or-delete for each under (b).
3. Lines 58, 82 | "a parity test asserts" name-free display; it covers `SourceDbEvidenceError` only (`IMP/parity.rs:487-516`) | narrow the claim.
4. Line 68 | password-line rule omits refusal of empty lines and NUL bytes (`IMP/direct/tests.rs:106-117`) | add.

### e-stored-names.md - fix-needed
1. Line 32 | Kept names still list `deprecated-alias` and `G2-9`; the body uses frozen-format entries only (DEC-032 item 4) and that class does not exist at `fdf932b` | remove both.
2. Line 50 | "store success removes previous" holds only when the swap created a previous file (`LOC:317-322`, `had_previous`) | qualify.
3. Lines 61, 74, 86 | rule 10 completes an interrupted migration "at the next admitted start or key mutation" and requires the supervised guard for every migration mutation, but `replace_key_and_tokens` and `remove_key_and_tokens` take no guard (`LOC:145-198`) and stay in the unchanged-signature table | recommended: drop "or key mutation" (DEC-032 names service start only); otherwise add a guard parameter and list the signature change.

### 11-latest-position.md - fix-needed
1. Line 324 (11-7 partial) | test range 2040-2100 is short; the pins run to about 2118, and the test (`src/storage/db/tests/vehicle_identity_tidy.rs:1944-2164`) also pins refusal of `SCHEMA_VERSION + 1` with `UnsupportedSchema` and the kind binding of `source_db_current_source` | correct the range and add both pins.
2. Line 129 | directory rule omits refusal of `.` and `..` components (`src/runtime/development_event_log.rs:280-319`) | add.
3. Line 244 | key error placed under the invalid-configuration prefix; a bad key raises the separate `ConfigError::InvalidImportSourceKey` with its own message | separate it.
4. Line 286 | "version 0 follows the creation path" holds only for an unmarked empty database; Hub-marked version 0 is refused below floor, non-empty unmarked is refused on application id | state the condition.
5. Line 248 | the key-mismatch log message (`src/storage/db/errors.rs:124`) is reproduced word for word as quoted fragments, bypassing the literal check | declare the full template in Kept names (DEC-032 item 6) and drop the fragment reconstruction.

### 13-sync-pack.md - fix-needed
1. Lines 801-802 (13-15 partial) | still reproduces two runs of `PRO/physical-delta-pack-v1-contract.json:24` (the absent-drive and reader-detach wording) | cite the `closure` field by path and field name (DEC-032 item 1) and reword.
2. Line 1087 | `signed_full_snapshot_manifest` caller "SYN physical_fragments" is wrong; that file calls only the `_with_limits` form (`SYN/physical_fragments.rs:21,375`); production callers `IMP/importer.rs:1343,1697` | correct.
3. Line 691 | "non-blank" version text; the hub rejects only empty, NUL or over 16384 bytes (`HPK/validation.rs:997`, `HPK/validation_helpers.rs:166-171`) | say non-empty.
4. Line 1165 | carrier list called complete but omits `HPK/tests/schema22_contracts.rs:262,266`, `HPK/tests/schema22_core.rs:12,863` | add them or drop "complete".
5. Line 497 | heading "Owned staging kinds" also covers unrelated names (lines 499-511) | split the heading.
6. Line 630 | does not say that a WMI outside the six yields no VIN facts (`HPK/vehicle_identity.rs:92-96`) | add one sentence.
7. Line 805 | says profile 1.3 clients receive a full replacement; they never receive a changed set and keep signed no-op and 409 replacement (`PRO/profile.json:11`) | correct.
8. Line 1071 (unchanged row, low) | `new` callers omit `COL/collector/owner_supervision.rs:1910,1986`, `SYN/updates_delivery.rs:628,1335` and others listed in `r2/item-13a.md` | complete or mark as main callers.

### STOP-13-5 (DEC-033; not a sheet fix)
The sheet at line 776 lists the eleven 2.2 tables (verified against `src/sync/hub_pack.rs` and `PHYSICAL_TABLES_2_2` in `HPK/physical_row_scan.rs`), documents options (a) structural verification and (b) exact texts under G's exception, states the client-check prerequisite, marks the part not ready, and copies no SQL. A ruling must settle: (1) evidence whether any client (App core, TypeScript SDK, Home Assistant) compares 2.2 table text; (2) option (a) or (b), and under (a) the exact column inventory rules that replace text comparison; (3) whether existing on-disk 2.2 packs, pack bytes and slice digests stay verifiable unchanged; (4) what happens to the hub tests that pin the DDL text; (5) the tie to the G2-5 pack redesign and M07, and when area 13 becomes ready for handover.

### Outside the sheets (manager)
- `.plan/milestones/M05-independence.md:66` M05-T05 `files:` still lacks `src/runtime/config.rs`, `src/runtime/config/tests/n1.rs`, `docs/guides/cli.md`, `docs/guides/configuration.md`, which sheet b line 138 now puts in scope; DEC-032 item 5 widened it by two paths only. Widen the line or rule before the M05-T05 brief.

## 3. Design choices beyond behaviour at `fdf932b` (changed since round 1)

U = user-visible, P = persisted data, O = owner-protected file. No sheet now proposes an O change (D6 dropped).

| Sheet | Line | Rule | Flags |
|---|---|---|---|
| b | 50, 51, 70 | former verb and config table accepted as hidden aliases with fixed stderr warnings; verb detected positionally after global options | U |
| b | 71 | config warning emitted once per process by the binary; service start logs one warning event; loaders pure | U |
| b | 48, 49, 71, 122 | file holding both tables refused with a new name-free error variant | U |
| b | 72 | former verb plus former flag print two warning lines, verb first | U |
| b | 74 | each alias removed one release after it ships (BACKLOG item) | U |
| b | 75 | `deprecated-alias` class enabled with `G2-9` review date in `milestones.json` (approved by DEC-032 item 5) | policy growth, not O |
| d | 49, 86 | D1 (b): delete report type, constructor, refusal and importer method, `PARITY_PRESERVED_KEY` and its digest case, two `frozen-history` allow entries | P (frozen pin dropped; no stored copy exists) |
| e | 61 | migrating rename at service start; equal duplicates coalesce to the neutral copy | P |
| e | 61 | migration also completes at key mutation (beyond DEC-032; see e-3) | P |
| e | 61, 111 | new `AmbiguousKeyFileNames` refusal on differing bytes (carrying enum not named) | U, P |
| e | 62 | removal (sign-out, provider switch) can refuse on a name conflict | U, P |
| e | 63, 116 | differing marker pair keeps the handover gate closed | U, P |
| e | 64, 123 | old spellings as frozen-format constants in `src/runtime/legacy_names.rs`; each needs a digest row in `frozen_values_hash_to_the_recorded_digests` | P |
| e | 68-70 | documented reverse-rename rollback; bundle restore is not a rollback tool; release-note duty | U, P |
| 11 | - | none | none |
| 13 | - | none new | none |

## 4. `M05-T02/notes.md` contradictions

Round-1 results stand (`check-r1.md` section 4). The one refuted claim (hub SQL header naming the source project) is withdrawn in notes and fix log. New notes text (b: config and guide paths must follow DEC-032) is confirmed, and is the manager item above.

## 5. Hand-off

No sheet is ready as written; d needs wording only. After the edits above, no further review round is needed (DEC-032): the manager can accept each sheet on a diff check of the listed lines plus a rerun of both checkers. Area 13 stays not ready under DEC-033 until STOP-13-5 is ruled.
