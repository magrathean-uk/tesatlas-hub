## RESULT REV-M05-R912-X
status: partial
summary: verdict: independent - row 9, non-SQL schema and admission
verdict: rewrite-needed - row 12, import projection
reviewed: eefa1b18eb1340dc521bb8abf40b6d05574983b2
Comparison completed; sandbox denied writing findings.md. Findings follow below.
changes: none
verification: frozen revisions and clean git status PASS; in-memory comparison scan PASS; findings.md write FAIL; clean-development doctor FAIL, lifecycle-lock owner unverifiable
risks: static comparison only; required findings file remains unwritten; storage ownership remains unverified
questions_for_g: none
### Findings

H paths are relative to `src/import/source_db/`. U paths are relative to upstream `lib/teslamate/`, except explicit `priv/` and `test/` paths.
A = pinned e8d24886f97f22469c2675f89be843f6d401c76a. B = v4.3.0, 33d200b2fba9d5138803916a788cef5eae31b1aa; B paths additionally start with `elixir/`. Citations default to A.
Scope: rows 9 and 12 only. Row 5 and O1-O4 belong to REV-M05-R5B. Binary rows were included as explicitly requested, preserving their row-10 exclusion.
Method: read the stated criteria and decisions; inventoried all named files and related reader tests; compared declarations, field ordering, selection rules, fallbacks, aggregation, comments, hashing, pagination and recovery.
An in-memory twelve-token comparison covered all named Hub files plus reader/tests.rs against upstream lib/, test/ and migrations: 278 files in A, 290 in B. No matching window occurred in the named files. This supplements structural comparison.
Both upstream migration directories contain 105 identifiers and recompute the Hub’s recorded digest, ea850d1b038c4af950db32e7a0939aa5ebe8f1dcefe5e56dcd592f3451038868, using sorted fourteen-digit identifiers with terminating newlines.

| Area / Hub path:line | Nearest upstream path:line | Class | Reason |
|---|---|---|---|
| 9 schema.rs:22; schema/tests.rs:5 | priv/repo/migrations/20260808090000_recalc_charge_energy_used.exs:1 and migration filenames | SAME-FACTS | Pins, identifiers and digest describe database history; migration bodies are not reproduced. |
| 9 schema.rs:180,228,297 | log/car.ex:8; log/position.ex:7 | SAME-FACTS | Table/type vocabulary describes source relations and PostgreSQL representations. |
| 9 schema.rs:335,364,415 | log/car.ex:8; settings/car_settings.ex:7; settings/global_settings.ex:5 | SAME-FACTS | Car/settings fields and physical constraints are imported-format facts. |
| 9 schema.rs:491,524 | log/drive.ex:8; log/position.ex:7 | SAME-FACTS | Stored-column catalogues do not reproduce lifecycle algorithms. |
| 9 schema.rs:557,583 | log/charging_process.ex:8; log/charge.ex:7 | SAME-FACTS | Session/sample fields and types are required for decoding. |
| 9 schema.rs:613,626 | log/state.ex:7; log/update.ex:7 | SAME-FACTS | Field identities and nullability describe stored rows. |
| 9 schema.rs:642,759 | locations/address.ex:5; locations/geo_fence.ex:7 | SAME-FACTS | Source descriptors contain format facts rather than geocoding or containment logic. |
| 9 schema.rs:822,873,903,1309 | log/car.ex:8; log/drive.ex:8, nearest schema analogies | INDEPENDENT | Rust projection descriptors and dispatch have no matching upstream admission structure. |
| 9 schema.rs:1375,1392,1435,1455,1485 | import/row_validator.ex:61, nearest validation analogy | INDEPENDENT | Hub validates observed metadata and complete migration history; upstream validates event fields. |
| 9 schema.rs:1560,1572 | priv/repo/migrations/20190330180000_create_states.exs:5; settings/global_settings.ex:6; locations/geo_fence.ex:13 | SAME-FACTS | Enum labels and ordering belong to the source format; validation is independently expressed. |
| 9 schema.rs:1591 | log/car.ex:24; settings/car_settings.ex:16 | INDEPENDENT | Hub cardinality admission differs from upstream association/changeset handling. |
| 9 schema/tests.rs:113,298,348,405,660,698,740; schema.rs:1606 | test/teslamate/import/row_validator_test.exs:1, nearest test analogy | INDEPENDENT | Metadata mutations, refusal cases and display checks use Hub-specific machinery. |
| 12 projection.rs:32,45,63,76 | import.ex:23,444, nearest orchestration analogy | INDEPENDENT | Selected-car history and open-session bridges differ from CSV event replay. |
| 12 projection.rs:153,175,211,245,271,297 | log/car.ex:8; log/drive.ex:8; log/position.ex:7; log/charging_process.ex:8; log/charge.ex:7; locations/address.ex:5 | SAME-FACTS | Typed inputs represent stored source rows. |
| 12 projection.rs:307,338,374 | settings/car_settings.ex:7; settings/global_settings.ex:5; log/car.ex:8 | SAME-FACTS | Physical conversions preserve source widths, nulls and text. |
| 12 projection.rs:421,445,473,589 | log/state.ex:7; log/update.ex:7; locations/address.ex:5; locations/geo_fence.ex:7 | SAME-FACTS | Direct physical mapping transports the imported format. |
| 12 projection.rs:623,690,766,817 | log/drive.ex:8; log/position.ex:7; log/charging_process.ex:8; log/charge.ex:7 | SAME-FACTS | Field-preserving conversions contain no upstream aggregate recomputation. |
| 12 projection.rs:538 | locations/geo_fence.ex:21 | INDEPENDENT | Import activation preserves raw names and uses distinct ID/centre/radius checks. |
| 12 projection.rs:883,915,1586 | log.ex:58,687,707 | INDEPENDENT | Stored-state mapping, incomplete-update filtering and firmware ordering differ from upstream writes. |
| 12 projection.rs:951,976,1347,1593,1699,1735 | import.ex:444,552, nearest orchestration analogy | INDEPENDENT | Reports, duplicate checks, joins and snapshot assembly have different structure. |
| 12 projection.rs:1003,1026,1719 | log.ex:459; B log.ex:501 | INDEPENDENT | Extrema and counter subtraction use different accumulation; upstream’s zero-counter/max fallback is absent. |
| 12 projection.rs:1020-1023 | log.ex:452-458; B log.ex:494-500 | DERIVED | Both restrict charger-type evidence to positive-power samples, a behavioural filter beyond schema facts. Hub selects the last eligible type; upstream selects a mode. |
| 12 projection.rs:1055,1560,1568 | log/car.ex:8; log.ex:640; B log.ex:682 | INDEPENDENT | Car fallbacks and efficiency normalisation do not reproduce upstream’s efficiency-estimation ladder. |
| 12 projection.rs:1577-1578 | log.ex:672; B log.ex:714 | SAME-FACTS | The upstream UI/log reference survives in neutralised wording and describes a unit conversion without reproducing text. |
| 12 projection.rs:1102,1179,1225,1317 | log/drive.ex:8; log/position.ex:7; log/charging_process.ex:8; log/charge.ex:7 | SAME-FACTS | Field transport and relationships are independently expressed; output at 1296 carries the separately identified DERIVED result. |
| 12 projection.rs:1267-1287 | log.ex:463-489 | INDEPENDENT | Stored values take precedence and intervals expand around samples; upstream recomputes session statistics. |
| 12 fragments.rs:41,170,284,312,414,477,533,560,648 | import.ex:490,552, nearest batching analogy | INDEPENDENT | Sealed-stage pagination, adaptive limits and typed fragments differ from CSV event streams. |
| 12 fragments.rs:733,771,794 | log.ex:447; B log.ex:489 | INDEPENDENT | Relation lookup and bounded sample paging are distinct; the observe call carries the DERIVED selector. |
| 12 fragments.rs:875,941,1091,1225,1636,1715 | import.ex:23,490, nearest concurrency analogy | INDEPENDENT | Worker queues, pack accounting and byte-aware accumulators have no matching upstream implementation found. |
| 12 projection_state.rs:43; projection_state/model.rs:7,45; capture.rs:24,242,426 | import/checkpoint.ex:9,15,225; import/run.ex:8 | INDEPENDENT | Per-row canonical digests, sparse payloads, entity cursors and resource limits differ from file/run checkpoints. |
| 12 projection_state/store.rs:7,306,654; spool.rs:10,194,381; transfer_validation.rs:3,135,287,497 | import/checkpoint.ex:50,59,115; import/row_validator.ex:61, nearest analogies | INDEPENDENT | SQLite sparse state, tombstones, private spool recovery and sealed-transfer validation have different structure and sequencing. |
| 12 reader/binary_rows.rs:3,29,57,178,273,438,566,676 | log/car.ex:8; log/drive.ex:8; log/position.ex:7; log/charging_process.ex:8; log/charge.ex:7; locations/address.ex:5 | SAME-FACTS | Decoder ordinals and widths transport source fields; bounded asynchronous COPY machinery is independent. |
| 12 reader/binary_rows.rs:81,111,373,412 | settings/car_settings.ex:7; import/row_validator.ex:61 | INDEPENDENT | Decode helpers, allocation caps and conversions differ; source fallback defaults remain format facts. |
| 12 projection/tests.rs:241,585,736,807,851,870,909,950; fragments/tests.rs:10,652,888,1132; projection_state/tests.rs:98,455,748; reader/tests.rs:694,1653 | test/teslamate/log/log_charging_test.exs:175; test/teslamate/import_test.exs:1; test/teslamate/import/row_validator_test.exs:1 | INDEPENDENT | Physical-preservation, fragment, isolation, tamper and transaction tests have no shared test sequence found. |
| Supplemental reader/tests.rs:883,1144 | log/car.ex:36; locations/address.ex:33-34; B log/car.ex:38 | SAME-FACTS | The lexical scan’s three matching windows contain source-column lists. |

Row 9 requires no clean rewrite in the reviewed non-SQL portion. Row 12’s rewrite must cover charger-type eligibility/selection at projection.rs:1020-1023, its output at 1296, and shared callers through project_vehicle and fragments.rs:771-820, with fresh tests for power, missing/competing types and ordering.
No VERBATIM item found. The surviving efficiency comment is not additional rewrite scope; its upstream evidence is a log message. These findings do not replace the separate spec/tests review or close M05 overall.
