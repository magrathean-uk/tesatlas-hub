## RESULT PREP-M01-T11
status: done
summary: Interface sheet, writer brief and review brief exist. The no-code check against the V2 hub files found no code in any of them; triage is in evidence.md. Test count is 68: m2v2a 52 (lib 23, bin 29), m2v2b 16 (bin 9, feature 7). Both briefs name the counts, literal /Volumes/4TB paths and the per-stage PLAN_CODEX_EXTRA_WRITABLE roots.
changes: /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/sheet/interface-sheet.md; /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M01-T11.md; /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/REV-M01-T11.md; /Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/ (evidence.md, tools/nocode_v2.py, nocode2/)
verification: tools/nocode_v2.py over 110 reference files (old-v2 delta, hub HEAD, V1 snapshot) gave 3 code runs, 14 literals and 0 SQL for the sheet, 16 runs and 2 literals for the writer brief, and 0 runs and 1 literal for the review brief. All were output-shape fragments, cargo flags, selector paths, scope names or plain phrases, so no sheet edit was needed. PASS.
risks: Every V1 line number in the sheet is provisional until V1 round 8 lands (P6). Sheet section 8 lists open items O-1 to O-4 for the coordinator, covering sign-in values, read-fenced V2 work, stage B fixture questions and the stage-B prefix count.
questions_for_g: none

### Findings
Provisional V1 interfaces (sheet section 8, pending `api_changes_for_v2` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`):
- P1: Legacy constructors `from_hub_source_db_store_for_admitted_user` and `from_hub_source_db_store_observer_for_admitted_user`, which will take the vault.
- P2: Fleet constructors `FleetAuthManager::from_store_for_supervised_start`, `from_store_for_admitted_user` and `from_store`, which will take the vault.
- P3: `CredentialVault::open`, `open_credential_vault_for_entry` with `CredentialVaultEntry` and `CredentialVaultEntryError`, and the release of the credential connection on vault drop.
- P4: `persist_fleet_setup_credentials`, `validate_stored_fleet_credentials` and `stored_fleet_scope_summary`.
- P5: the vault test fixtures (finding 2) and the CT103 cut-point probe (finding 6).
- P6: every V1 line number, plus the collector call sites in `terrain.rs` and `fleet_setup.rs` that build managers.

sha256:
- sheet: 4a730043667e1d498dd809094581be014170e5a92eb47d00b9a478a9b2afc901
- M01-T11.md: db11b5325b436f40da2c3ca62c221e30c9cf7ba76935ccbb952ef97f3d62c3b4
- REV-M01-T11.md: 2435ed2b1770a0691b377581ebdfe0c8064030d6ae717a8bca7e66c3d3fb1915

Evidence: /Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/evidence.md
