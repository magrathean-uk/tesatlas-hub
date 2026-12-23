## RESULT REV-M05-R912-O
status: done
summary: verdict: independent - row 9 (non-SQL schema and admission)
verdict: rewrite-needed - row 12 (import projection), one DERIVED item
reviewed: eefa1b18eb1340dc521bb8abf40b6d05574983b2
The DERIVED item is the importer's charger-type rule: it only uses samples with positive power, which is upstream's choice. The clean-room C2 replacement already exists but is not wired in yet (dead_code). I agree with both Codex verdicts and add four findings it missed.
The audit-12 comment citing the upstream UI log is still in the code, at projection.rs:1577-1578.
changes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R912-O/findings.md (written)
verification: compared hub migration IDs with upstream filenames in both revisions and recomputed the digest: pass; matched hub function names against upstream function names: pass; scanned comments and strings for five-word matches: pass (only SPDX headers and a column name); no builds, cargo, git writes or network
risks: the C2 caller contract also drops the sample fallbacks for NULL process columns at projection.rs:1262-1273, which are SAME-FACTS; the writer needs to settle this with the C2 owner | the two callers order samples differently (by date and id, or by id only), so the charger-type result depends on which path runs | static review only
questions_for_g: none
### Findings
Upstream L = lib/teslamate/log.ex (e8d24886); hub paths are under src/import/source_db/. Full table, unit map and method are in findings.md.
- R9-1 schema.rs:22-49 and schema/tests.rs:5-111 against priv/repo/migrations: SAME-FACTS. The 105 IDs and their digest are facts the source database stores.
- R9-2 to R9-4 schema.rs:180-292, 335-1060 and 1560-1586 against migrations and Ecto schemas: SAME-FACTS. Names, types, nullability and enum labels are schema facts; the column order is the hub's own.
- R9-5 schema.rs:1390-1599 against database_check.ex:19-75: INDEPENDENT. Upstream only checks the PostgreSQL version.
- R9-6 schema/tests.rs: INDEPENDENT. The fixtures and assertions test the hub's own admission rules.
- R12-1 projection.rs:1020-1024 against L:451-457 (v4.3.0 log.ex:493-499): DERIVED. The positive-power filter is upstream's design choice, not a schema fact. The selection itself differs (the hub keeps the last sample, upstream takes the most frequent type). No test covers it.
- R12-2 projection.rs:1025-1049 and 1262-1285 against L:459-504: SAME-FACTS. Plain first/last values and a counter delta, used only when the stored value is NULL.
- R12-3 projection.rs:1577-1578 against L:672: SAME-FACTS. The upstream-citing comment survives and should be reworded in the naming pass.
- R12-4 projection.rs:545-575 against geo_fence.ex:31-33: INDEPENDENT. The radius cap is now the smallint maximum, not upstream's form limit.
- R12-5 to R12-7 project_car, state, update, drive, position and vehicle projection: SAME-FACTS or INDEPENDENT. Labels are copied as stored; the derived marketing-name test assertions are gone.
- R12-8 and R12-9 fragments.rs, projection_state/* against import/checkpoint.ex and run.ex: INDEPENDENT.
- R12-10 reader/binary_rows.rs: SAME-FACTS. The defaults match the migration defaults.
- R12-11 the three row 12 test files: INDEPENDENT.
Row 12 rewrite must cover:
1. The three sample-derived session fields in projection.rs:1011-1024 (DC flag, peak power, charger type) and their outputs at 1296, 1308 and 1310. Replace them with C2's charge_session_kind and charge_display_aggregates (imported_charge_aggregates.rs:18-84).
2. The callers in projection.rs:1476-1521 and fragments.rs:771-821, sorting samples by timestamp then id.
3. New tests: zero, positive and missing power; competing types; samples out of id order; C2 T90.
4. Coordinate the NULL fallbacks at 1262-1273 with the C2 owner.
5. Reword the comment at 1577-1578.
Codex reconciliation: I confirm its row 9 and row 12 verdicts and its DERIVED item, and widen the rewrite scope as listed above. I dispute one point: Codex calls the comment at 1577-1578 "neutralised", but it still cites upstream's own UI log line. Codex missed the unwired C2 replacement, the sample-order mismatch between the two callers, the absence of a test for R12-1, and the removal of the marketing-name test assertions.
