## RESULT REV-CX-M03-T21
status: done
summary: verdict: changes-required
  reviewed: 8cb9a7c
  No: post-window sync still depends on another import, and valid stored charge samples can be omitted.
  Earlier resolver-bypass and transitive-overlap findings are closed by inspection.
changes: none
verification: PASS - frozen-commit inspection using git diff efc4517..8cb9a7c and git show; git diff --check efc4517..8cb9a7c. No builds or tests run, as instructed.
risks: Inspection only; sandbox prevents writing progress.md or evidence files.
questions_for_g: none
### Findings

1. **P1 - A completed window does not publish the 1.4 target.** `src/storage/db/physical_v3_admission.rs:720` accepts only previously recorded snapshot IDs, and `src/import/source_db/importer/physical_route.rs:150` records them only during import. After the first window, fresh bootstrap and existing-client sync therefore return 406 until another import. After subsequent windows, the previous planned head remains eligible, allowing stale data and `no_op` while the store contains new sessions and children. The test at `src/import/source_db/importer/seam_physical_route_tests.rs:423` explicitly expects the first refusal and then performs an import before checking synchronisation. **Fix:** publish the seam-aware physical target at handback; verify fresh bootstrap and existing-client changes-since immediately after window closure, before another import, including a second window.

2. **P1 - Valid stored charge samples disappear from both client paths.** `src/import/source_db/importer/physical_route.rs:536` returns `Ok(None)` whenever energy added, charger power or ideal range is absent; the caller at `:328` omits that sample and publishes the head successfully. These are valid lifecycle rows: `src/runtime/lifecycle/drive_and_charge.rs:1939` does not require those three values, and `:2249` preserves their absence. A collected sample with `ideal_range_km = None` therefore remains in the store but never reaches either a fresh or existing 1.4 client, even after repeated imports. **Fix:** resolve a supported representation for these rows before claiming exact parity; add served-pack regressions for each missing field. If the frozen schema cannot represent them, report the design constraint instead of accepting a lossy target.

### For the backlog

None.
