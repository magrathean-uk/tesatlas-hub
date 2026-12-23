## RESULT M01-T01
status: done
summary: Rulings 1 to 3 are in `part-check.sh` and `part-checklist.md`: path normalisation, `cd` tracking, ANSI-C decoding, quote-aware record boundaries, `parsed_cmd` audit, matching shared-tool hits to ours, spawns counted as hits, full find expression evaluation, substitutions kept inside their command, `python3 -I -B`, and the `unverifiable` class. The checklist records the residual interpreter risk and the corrected M coverage wording.
  Selftest: 60 of 60 (33 earlier, 15 reviewer R1-R15, controls C1-C2, 10 extra cases X1-X10). Audit-only runs on the real logs exposed two classifier bugs (records with no status line; escaped-quote literals); both are fixed and the runs repeated.
  Per part, real / unverifiable: E 46/28, K 3/18, S 7,266/505, M 543/723, V2 1/120 (V2 rebase round still missing). No count mismatch and no hit found only by the shared tool. Detail: `.plan/work/M01-T01/evidence.md` (round-3 section).
changes: $TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh, $TESLATLAS_LAB/v7/G2-4/M2-prep/part-checklist.md, part-check-logs/ (new run dirs E/K/S/M/V2-20261108T2159-2200Z), .plan/work/M01-T01/evidence.md, .plan/work/M01-T01/review-r2-answers.md
verification: `bash -n part-check.sh && part-check.sh selftest` pass (rc 0, 60 of 60); `part-check.sh BOGUS` rc 2 pass; `PART_CHECK_AUDIT_ONLY=1 part-check.sh E|K|S|M|V2` ran, each rc 1 (expected fail); no cargo or build
risks: Unverifiable is deliberately broad: any Python file call with a non-literal path and any read of a variable path such as `$TMPDIR/x`. That is the bulk of the 1,394 records M01-T08 must classify.
  Accepted residual risk: reads built inside interpreter code by other means (helpers, exec/eval, node/perl/ruby file APIs, scripts written and run later) are caught only by the literal text scan.
questions_for_g: none
