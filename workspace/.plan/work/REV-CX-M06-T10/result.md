## RESULT REV-CX-M06-T10
status: done
summary: verdict: changes-required
  reviewed: 1e08acf
  Independent Codex review of the Claude-authored commits completed; no previous review had occurred.
  Read-only sandbox prevented findings.md and progress.md writes; all findings follow inline.
changes: none
verification: PASS frozen HEAD, clean tree, diff --check, layout, provenance, strict name policy and own-code scan (zero hits). Inspected confirmation and final verification logs. No builds or tests run.
risks: Static review; resource-exhaustion cases were not executed.
questions_for_g: none

### Findings

1. **Blocking - backup and restore still hold history-sized collections in memory.** `hub/src/storage/data_recovery/encrypted_backup.rs:1083` and `hub/src/storage/data_recovery.rs:1399` call `current_schema_22_noop_pairs_in`, which collects every stored manifest and its complete payload before selecting current snapshots (`data_recovery.rs:1984`). Restore also reaches whole-table vectors and the snapshot cursor map in `hub/src/storage/data_recovery/cursor_reissue.rs:151`, `:173` and `:281`. Catalogue checking materialises all referenced packs; its retired-lineage join additionally duplicates the complete lineage manifest for each pack (`hub/src/storage/db/catalogue_maintenance.rs:50`), allowing quadratic memory and processing costs. Removing the archive member list therefore does not establish bounded memory for a real large catalogue. The 64 MiB no-op limit is checked after the manifest collection.
   **Required fix:** stream or page the catalogue checks, current-snapshot selection and cursor reissuance, using database-backed lookups instead of history-sized maps. Avoid duplicating or repeatedly parsing lineage manifests per pack, and account for large individual manifest payloads. Extend the footprint regression with referenced monthly packs and retained catalogue history. The current test adds unreferenced files (`hub/src/storage/data_recovery/tests/m06_t10.rs:46`), leaving these paths almost empty.

2. **Blocking - capacity admission ignores member-dependent storage overhead.** `hub/src/storage/data_recovery/encrypted_backup.rs:984` and `:1635` admit only payload bytes plus 5% and 8 MiB (`hub/src/storage/data_recovery.rs:705`). V5 permits arbitrarily many tiny, distinct, correctly hashed packs. One million distinct three-byte bodies declare about 3 MB, but restore can allocate roughly 4 GB on a filesystem allocating 4 KiB per file, before directory metadata. Backup also omits record headers and encryption overhead, while its unbounded pin transaction writes live catalogue/WAL rows before destination admission (`encrypted_backup.rs:418`). These operations can exhaust storage despite passing admission.
   **Required fix:** budget member-dependent archive overhead, filesystem allocation and metadata, and live pin/WAL growth using checked arithmetic before the corresponding writes. Maintain a free-space reserve during streaming. Add low-space regressions with many tiny members, including a bundle damaged near its end.

3. **Blocking - a v5 bundle accepted by the producer can still exceed restore’s fixed no-op directory ceiling.** `hub/src/storage/data_recovery.rs:1483` calls the existing no-op validator, which reaches `read_directory` through `:2060`. That reader refuses more than 4,112 entries at `:2153`. The new producer instead permits no-op bodies up to 64 MiB (`hub/src/storage/data_recovery/encrypted_backup.rs:1088`), allowing 4,113 small bodies. Such a backup can be created and verified but cannot restore.
   **Required fix:** validate streamed no-op directories without the listed-format entry ceiling, preserving exact catalogue correspondence and bounded memory. Add a producer-to-restore regression above 4,112 no-op members.

4. **Blocking - newly created plaintext backups retain the prohibited history-dependent cap.** `hub/src/storage/data_recovery.rs:353` still supplies 4,096 to the creation path, which refuses larger inventories at `:385`; manifest creation and validation retain further listed-format limits. M06-T10 contains no plaintext exemption: it requires that no member or manifest limit growing with history refuses a backup. Documenting the restriction does not satisfy that acceptance condition.
   **Required fix:** provide streamed member metadata for newly created plaintext directory backups and their verification/restore paths, retaining compatibility with historical listed formats. Cover creation, verification and restore above the old ceiling.

The new record parser bounds path allocation, enforces canonical paths and unique ordering, and checks accumulated sizes before creating each member. No separate path-escape or reachable counter-overflow defect was identified.

Existing tests were not weakened. Removing byte equality for re-signed no-op bodies from the new compatibility test is justified. The logs substantiate the reported failing-first ceiling test and final 77-pass result, but those checks do not cover the findings above.

No apparent copied/adapted implementation or new third-party attribution marker was found. This diff does not worsen the specific faults recorded in REV-CX-M06-T08, REV-CX-M06-T09 or REV-CX-M06-T12.
