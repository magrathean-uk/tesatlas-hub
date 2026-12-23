## RESULT M01-T02

status: done
summary: Repaired the ACL helper refusal and Owner renewal test gate; V2 interfaces unchanged. V1 ledger 190/190; remaining V1 markers 0. [Report](./.plan/work/M01-T02/report.json). Metadata gaps 6: GAP-INHERITED-METADATA, GAP-R8-RESULT-MISSING, GAP-R9-RESULT-MISSING, GAP-R10-RESULT-MISSING, GAP-R11-RESULT-MISSING, GAP-R12-RESULT-MISSING.
changes: 6 changed, 0 added this round: private_directory.rs, hub_user_process.rs, credential_vault.rs, credential_vault/fixtures.rs, credential_vault/tests.rs, collector/tests/supervised_fix2.rs. Cumulative inventory: 78 changed, 10 added.
verification: Passed/failed/ignored: V1 43/0/0; C5 4/0/0; E/K/S/M 74/0/0; Fleet API 29/0/0; Fleet 19/0/0; State 122/0/0; Stream 164/0/0; Legacy 163/0/0, with 60 clean runs at 6 threads and 20 at 3; Collector 710/0/1 across 5 clean runs; private directory 35/0/0; storage 538/3/1. Permitted V2 failures: source_db_legacy_token_store_zeroizes_ciphertext, source_db_token_import_loads_and_reopens_as_one_row, source_db_token_replacement_is_atomic_and_refresh_schedule_is_strict. Final check passed; positive warning deltas 0.
risks: Underlying macOS descriptor refusal mechanism remains unproven; storage lifecycle diagnostic remains failed without repair; coordinator fence audit, independent review and full suite pending.
questions_for_g: none
