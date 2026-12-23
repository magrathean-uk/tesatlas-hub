## RESULT CLS-K
status: done
summary: Classified all 14 flagged records of Part K (21 hit lines: 3 real, 18 unverifiable) from round-3 run K-20261108T215955Z-30289. Result: guard-literal 1 (writer-codex r14, whose 2 unverifiable hits are resolved-safe), resolved-safe 13; path-mention 0, ruled 0, possible-read 0.
The 14 entries are the distinct flagged records; their hits sum to 21, matching the audit's "real 3, unverifiable 18" for K. The 6 exclusion lines in writer-codex r3 are accepted by the rule and are not flagged.
Rulings: M2P-29 is at coordinator-rulings-m2prep-20261027.md:61 and M2P-72(d) at :305. M2P-29 rules on Part E and M2P-72(d) on Part M, so neither covers a K record.
changes: $TESLATLAS_LAB/v7/G2-4/M2-prep/dispositions/K.json (new, sha256 8cf3dd7a173d); .plan/work/CLS-K/summary.md, notes.md, tools/classify.py (new), tools/extract.py and tools/analyse.py (copied unchanged from CLS-S)
verification: extract.py on the round-3 audit-1.txt dumped 14 records - pass. classify.py checks every entry against its hits, the real tokens and the record set - pass. Hit totals 3 real and 18 unverifiable match summary.txt - pass. All 14 records exited "succeeded" and their own output holds no fenced word - pass. Fence-regex scan of every CLS-K plan file finds 0 matches - pass.
risks: The fenced modules exist in the m2k mirror and pristine base, so the diffs behind r57, r32, r38 and r40 and the guarded cargo runs read them at tool level, with output kept in lab logs nobody displayed (the M2P-29 pattern, not ruled for K). See notes.md.
questions_for_g: none
### Findings
- Possible reads: none.
- guard-literal: writer-codex r14 (bffe8767ce99). Its 3 real tokens sit in a tuple the written proof script uses only to count mentions in its own redirected cargo log; no fenced file is opened.
- resolved-safe, by template:
  - Script writers: writer-codex r14 (its unverifiable hits), r18 and r36. The audited calls are text of a script written into the lab part-K directory; the record does not run them.
  - Diff-then-parse: writer-codex r57 and writer-fix r32, r38, r40. Diff header names are used only as keys, and a check that passed limits them to the four owned K files.
  - Literal-list readers: writer-codex r7, writer-fmt r19 and fix-round-2 r5.
  - Patch-by-replace: writer-fix r11 and r22. The hits sit inside replacement strings.
  - No file target: writer-fix r18 (rustfmt on stdin) and fix-round-2 r18 (process status).
- Per log: writer-codex 5 records (10 hits); writer-fix 6 (8); writer-fmt 1 (1); fix-round-2/OUT 2 (2). Detail is in .plan/work/CLS-K/summary.md.
