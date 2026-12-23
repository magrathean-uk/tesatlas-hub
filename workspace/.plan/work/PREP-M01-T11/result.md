## RESULT PREP-M01-T11
status: done
summary: Sheet section 8 items P1 to P6 now describe the final V1 at round-3 (tree 79148c7e...), with round-3 file:line, and they agree with `api_changes_for_v2`. Sections 0, 1 item 11, 3 and 3.1 were updated to match.
  Extra finding: the V2a D-052 change makes `credentials.rs` 7 lines longer, so in both mirrors the Legacy constructors sit at 588 and 614 (581 and 607 in round-3). The sheet and the writer brief both say this.
  The writer brief now has the final-V1 precondition, a vault-lifetime rule, a stop rule against the sheet's section 8, and the literal sheet sha256. The review brief now has the sheet hash check, DEC-045 and a stronger V1-contract lens.
  Test count is unchanged at 68: m2v2a has 52 (lib 23, bin 29) and m2v2b has 16 (bin 9, feature 7). The per-stage writable roots and the literal paths are kept.
changes: /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/sheet/interface-sheet.md; /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M01-T11.md; /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/REV-M01-T11.md; /Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/ (evidence.md round-3 section, tools/nocode_v3.py, nocode3/)
verification: `python3 -I -B tools/nocode_v3.py` (same method as round 2, with the round-3 snapshot added to the reference) exited 1 with 53 raw hits. Hits per document: sheet 3 runs and 30 literals, writer brief 16 runs and 3 literals, review brief 1 literal; no SQL in any. All 53 are output-shape fragments, cargo flags, selectors or plain prose, so no code was found (PASS after triage, evidence.md). The marker count was re-checked on round-3: 137 in 16 files, 18 of them in 2 fenced files. The 68 counts and the writable roots were confirmed in the briefs with grep.
risks: If the night gate moves V1 past round-3, the sheet and its hash go stale and PREP has to run again. Both briefs say this.
  The P4 Fleet setup seam stores with the replace-any policy. If section 1 item 2 needs a different policy for `setup-fleet`, the writer records a gap.
  The CT103 probe observer is visible only inside `crate::auth`, so `g24_m2_diagnostics` has to prove CT103 (d) through the durability probe-failure option.
questions_for_g: none

### Findings
Final V1 interfaces at round-3 (sheet section 8):
- P1: `credentials.rs` 581 `from_hub_source_db_store_for_admitted_user` and 607 `..._observer_for_admitted_user` (588 and 614 in the mirrors). Parameters: store (kept for status), data dir, endpoint, admission, loss, then the shared vault last.
- P2: `fleet_credentials.rs` 469 `from_store_for_supervised_start` and 503 `from_store_for_admitted_user`. Parameters: vault, data dir, admission, loss; the store parameter is gone. Both build through `from_vault` (438). `from_store` (522) still exists, but only under cfg(test).
- P3: `open_for_runtime` (credential_vault.rs 248) takes the store, admission, data dir and an optional loss observer, and returns `Arc<CredentialVault>`. Callers: terrain.rs 161, 425 and 493, and fleet_setup.rs 51.
  - `open` is at 262 and the bridge is entry.rs 15 / lib.rs 27. Opening takes the admission claim (hub_user_process.rs 53) and the store's connection.
  - Each can be taken once only in production. The release paths exist only under cfg(test) (hub_user_process.rs 20-25, plus the fenced lease). The guard test is `tests/credential_vault_production_claims.rs`:8.
  - V2 must open once and pass the vault on.
- P4: `fleet_credentials.rs` 140 `persist_fleet_setup_credentials`, 159 `validate_stored_fleet_credentials` and 195 `stored_fleet_scope_summary`. All take the entry, and the last two decrypt, so status must not call them.
- P5: the fixtures in `fixtures.rs`:
  - store-lifetime admission: `fixture_admission` 137 and `open_admitted_fixture_vault` 112;
  - revocation by replacing the lock file (user_lifetime_lock.rs 21);
  - `restart_fixture_context` 160 and `restart_after_revocation` 157;
  - 30-second bounds at 164 and 207.
- P6: every changed V1 line is mapped in the sheet. Changed: open 249 to 262, presence 366 to 399, load 370 to 403, stored_generation 404 to 437, rotate 532 to 565, store_supplied_entry 611 to 644, clear 625 to 658, begin_sign_in 635 to 668, store_hub_grant 651 to 684, aftercare 697 to 730, scrub 705 to 738, Fleet 504 to 503 and 524 to 522. The rest are unchanged.

sha256:
- sheet: a58bd430fad010b2218d122cf71fd2a5364dba13d65a176561d2a20c5e95c99f
- M01-T11.md: 25fbefdca8be3a463465ea15e0c5e5fb2ab2350e0486a130d6a87582dcc08a36
- REV-M01-T11.md: 4660bde04c71e412ca90fa91c1002337b0ec68113a0e2134a1fec7573b2d1e64

Evidence: /Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/evidence.md
