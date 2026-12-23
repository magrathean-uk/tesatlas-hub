## RESULT REV-CX-RECHECK-STORAGE-T3a
status: done  
summary: Verdict changes required at `d81d2e71`. Four findings closed and two P2 findings remain open.  
changes: `.plan/work/REV-CX-RECHECK-STORAGE-T3a/findings.md`, `.plan/work/REV-CX-RECHECK-STORAGE-T3a/progress.md`  
verification: `git show`, `git diff` and `git grep` completed. `git diff --check 98ba14c2..d81d2e71` passed. Static review only.  
risks: Encrypted backup can publish a catalogue that restore rejects. Invalid UTF-8 in a frozen record can prevent `doctor` from printing its integrity report.  
questions_for_g: none

### Findings

1. **CLOSED.** A damaged separator still selects the record, and canonical key validation refuses it before reclaim or directory backup proceeds. `src/storage/db/frozen_physical_base.rs:228,320`
2. **CLOSED.** Freeze checks the serving predicate inside the final insert transaction and before returning a matching existing record. `src/storage/db/frozen_physical_base.rs:411,484,515`
3. **CLOSED.** Ownership is correct for all eleven physical tables. `global_settings`, `car_settings`, `cars`, `addresses` and `geofences` are source-owned. The Hub ID range applies only to `drives`, `positions`, `charging_processes`, `charges`, `states` and `updates`. The address regression exercises the classifier directly. `src/storage/db/frozen_physical_base.rs:36,183`, `src/sync/hub_pack/physical_row_scan.rs:53`, `src/storage/db/tests/frozen_base.rs:577`
4. **OPEN (P2).** The strict reader checks the digest for retention, directory backup and both restore formats. Encrypted backup checks the live catalogue at preflight, then copies it without checking frozen records in the captured snapshot. Damage copied after preflight can reach a published archive that restore refuses. `src/storage/db/frozen_physical_base.rs:241`, `src/storage/db/maintenance.rs:693,1626`, `src/storage/data_recovery.rs:737`, `src/storage/data_recovery/encrypted_backup.rs:1123,1297`
5. **OPEN (P2).** Malformed JSON gets a keyed error and restore-from-backup guidance. Invalid UTF-8 in the record value returns a generic query error before keyed validation, so `doctor` exits before printing `catalogueIntegrity`. `src/storage/db/frozen_physical_base.rs:325`, `src/storage/db/maintenance.rs:1531`, `src/runtime/diagnostics.rs:345`
6. **CLOSED.** Census JSON omits `frozen_bases` when no record exists, including both sides of the reclaim report. `src/storage/db/catalogue_maintenance.rs:189,585`, `src/storage/db/tests/frozen_base.rs:684`

No new P1 or P2 defects identified beyond the two open findings.
