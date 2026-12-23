## RESULT CLS-PC
status: done
summary: Classified all 23 newly flagged records (161 hits) from the K, M and V2 audit-only runs. 22 records (156 hits) are names-only listings, searches with covering exclusions, or searches whose output shows no fenced line. They are merged as 156 new entries, and every existing entry is byte-identical. The one actual read is V2 writer-v2a-r1c record 34 (L06, 5 hits). It stays open as the coordinator's specifics ask, so the V2 audit-only run reports 5 open and fails on it alone, not the 0 open in Done when. The DEC-054 fixes for it are already in place: credentials.rs equals rebase-pristine and the custody test is in quarantine-L06. Full detail: `.plan/work/CLS-PC/summary.md`.
changes: M2/dispositions/K.json, M.json and V2.json (entries appended); M2/part-check-dispositions.json (156 entries appended; header rulings, sources and counts updated, new cls_pc block); new run directories under M2/part-check-logs; .plan/work/CLS-PC/ (summary.md, classification.json, tools/, open-*.json, audit-after-*.txt, selftest.txt, part-check-dispositions.before.json, dispositions-before/).
verification: part-check.sh selftest PASS 247/247. PART_CHECK_AUDIT_ONLY=1 open counts: E 0 CLEAN; K 0 CLEAN; S 0 CLEAN; M 0 CLEAN; V2 5 FAIL (only record 34's five tokens).
risks: (1) Two searches (M r41, V2 r47) had no exclusions but show no fenced line in their output; they are filed as resolved-safe, which goes beyond the three DEC-056 labels, and the coordinator can re-rule them. (2) M r331 also writes a base-to-mirror hub diff to part-M-r2/draft.diff. The audit does not flag it, and I did not examine the session's later uses of that file. (3) The K r3 log elides about 162 KB of output, all of it inside non-fenced handoff JSON.
questions_for_g: none
### Findings
- Records and hits by class:
  - path-mention: 2 records, 71 hits (K r3, V2 fix1 r2: file names only);
  - resolved-safe: 20 records, 85 hits (M 13 records, 50 hits; V2 7 records, 35 hits);
  - left open (actual read): 1 record, 5 hits.
- Coordinator labels:
  - read: 1;
  - names only: 9 records (2 list fenced names, 7 list none);
  - excluded: 11 (M records using the rgx.txt exclusion globs);
  - searched, no fenced line in the output: 2.
- Hits merged by log: K writer-codex 1; M transcript-554347d9 50; V2 writer-v2a-r1b 5, writer-v2a-r1c 15, writer-v2b-r1 5, writer-v2b-r1b 10, fix1 70.
- part-check-dispositions.json sha256: old f3ac3252eab3c843277907c49fa9c9b2c37c140c391f746cc9bda3e2a593cb8b (5517 entries), new 3f2d6cf68694464555718769907b50de15b36dffb759d2c49d0c07489c2d2c9e (5673 entries).
- Per-part files, new sha256: K.json ebaf6c20..., M.json e001bcae..., V2.json 304d3f56.... Full values are in summary.md.
- Possible reads among the merged records: none.
- The actual read is V2 writer-v2a-r1c record 34, session 01a1b17c-08d8-7170-b11a-154321104664: 25 lines of source_token_envelope.rs and 10 of credential_pairs.rs. That session wrote afterwards:
  - log line 12696: hub/src/auth/credentials.rs (D-052) and new hub/tests/credential_file_custody.rs; the custody test was patched again at 12785;
  - work files: part-V2a/safe-test-filter.py (12911), scope-audit.py (13119), diagnostic-delta.py (13245), safe-unit-filter.py (13463), make-checkpoint.py (13525, patched 14027), and part-V2a JSON outputs (14015, 14226).
- K and M have no reads, so no fresh-writer pass follows for the K or M files on task/M01-T05-admit-ekms.
