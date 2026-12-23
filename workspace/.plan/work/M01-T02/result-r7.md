## RESULT M01-T02
status: partial
summary: V1 ledger 190/190; collector baseline 140/140 covered. Two gaps: GAP-INHERITED-METADATA, GAP-FIXTURE-OPEN-INTERMITTENT. Report: /Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json
changes: 70 changed files, 9 added; remaining C10_UNAVAILABLE_V1 sites 0.
verification: cargo check PASS; 0 errors, 316 warnings, no positive per-file warning delta. V1 43/0/0; C5 4/0/0; E/K/S/M 68/0/0; Fleet API 29/0/0.
  Legacy 163/0/0; Fleet 19/0/0; State 122/0/0; Stream 164/0/0; Collector 710/0/1; Storage 538/3/1 (passed/failed/ignored).
  FAILED, permitted V2 only: storage::db::tests::source_db_legacy_token_store_zeroizes_ciphertext; storage::db::tests::source_db_token_import_loads_and_reopens_as_one_row; storage::db::tests::source_db_token_replacement_is_atomic_and_refresh_schedule_is_strict.
  Legacy and Collector combine full selections with focused reruns. Coordinator audit, night suite and independent review pending.
risks: 17 missing inherited before-hashes; one intermittent fixture-open failure; one recorded load-rule deviation at check-210.
questions_for_g: none
