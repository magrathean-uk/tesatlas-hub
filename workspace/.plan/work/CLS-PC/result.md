## RESULT CLS-PC
status: done
summary: All 14 newly flagged M recursive-diff records (110 hits) are resolved-safe. Each output shows only exit codes, counts, changed-file names, line numbers or test results, and no fenced file line. The merged file went from 5678 to 5788 entries; the first 5678 are content-identical. There are no actual or possible reads.
changes: M2/dispositions/M.json (14 record entries); M2/part-check-dispositions.json (110 entries, M source hash and count, DEC-058 ruling, `cls_pc_r3` block, recomputed counts); runner log directories; in `.plan/work/CLS-PC/`: part-check-dispositions.before-r3.json, summary.md (round 3 section), tools/build_r3.py, selftest-r3.txt, audit-r3-*.txt, open-M-r3.json.
verification: `part-check.sh selftest` PASS 368 of 368. `PART_CHECK_AUDIT_ONLY=1` CLEAN with 0 open for E, K, S, M, V1 and V2.
risks: The stored V2 counts were stale after round 2 (real_hits 129, records 79). I recomputed them from the entries (134, 80); no entry changed.
questions_for_g: none
### Findings
- `part-check-dispositions.json` sha256: old 40a5dd6308e99290304a67989ae6015bbd7298c4b0a8a12440169df39e96c78a, new 0a0cea3cb52e09bab166244c0e81a9bee6e75afe63ad85cb9d68b92d61a32b10.
- `dispositions/M.json` sha256: 979d78578642f936860805811a1d8f786790fd6eee1481e87f22270662995160.
- Records, all resolved-safe under DEC-030 and DEC-056:
  - Log `round3-fix1-audit/transcript-554347d9.jsonl`: r248, r294, r301, r302, r314, r327, r331, r342, r343, r348, r453, r512. That is 94 hits, 8 each except r331 with 6.
  - Log `round3-fix2-audit/transcript-a2d228d6.jsonl`: r82, r141. That is 16 hits.
- Possible reads: none. Actual reads: none.
- Per-record evidence is in `.plan/work/CLS-PC/summary.md`.
