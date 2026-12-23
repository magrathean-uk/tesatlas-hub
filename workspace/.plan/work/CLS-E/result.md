## RESULT CLS-E
status: done
summary: Classified all 28 flagged E records (round-3 audit E-20261108T215955Z-30153; 46 real and 28 unverifiable hit lines). E.json holds 28 entries, which equals the audit's 28 flagged records.
  Classes: guard-literal 10, path-mention 5, ruled 1 (M2P-29, writer-codex r1), resolved-safe 12, possible-read 0.
  M2P-29: coordinator-rulings-m2prep-20261027.md line 61 (second Part E writer, part-E2). M2P-72(d): same file line 305, not applied to any E record.
  Four records mix fence-path checks with a disclosure word and carry per-token `token_classes` for phase 2's exact entries.
changes: $TESLATLAS_LAB/v7/G2-4/M2-prep/dispositions/E.json (new, sha256 eb4911d631d5); .plan/work/CLS-E/summary.md, notes.md, meta.json, tools/classify.py (new), tools/extract.py, analyse.py, inner.py, find.py (copied unchanged from CLS-S)
verification: classify.py decision checks pass; independent audit-1.txt parse vs E.json: same 28 records and identical per-record hit counts, pass; log sha256 recomputed for all three logs, pass; fence-pattern scan of summary.md, notes.md, meta.json and tools: 0 hits, pass
risks: Compiler-log records were judged on what the log shows they printed and on their filter code. The redirected cargo logs themselves were profiled (counts only), not audited line by line.
questions_for_g: none
### Findings
- Per log: writer-codex 17 records (guard 8, mention 1, ruled 1, safe 7); writer-fix 7 (guard 1, mention 2, safe 4); fix-round-2 OUT 4 (guard 1, mention 2, safe 1). Full tables are in .plan/work/CLS-E/summary.md.
- Possible reads: none.
