## RESULT REV-TOOL-PC
status: done
summary: verdict: approve
reviewed: 01f6229f553a16e68e968e8a4400e9b27cf70a770f8ee4df58fd1a07c264ade6
Round-1 items 1-8, 11 and 12 are fixed. Every round-1 probe now flags or stays clean as intended; P13 (`du`) and P16 (`git ls-files`) stay outside the documented scope. Selftest PASS 368 of 368.
Five new non-blocking findings: ag optional-value table, tar with more than one `-C`, other copy tools outside scope, history reads, and one false positive. No audit-only regression in E, K, S, M, V1 or V2.
Full text: .plan/work/REV-TOOL-PC/findings.md; evidence in .plan/work/REV-TOOL-PC/r2/.
changes: .plan/work/REV-TOOL-PC/findings.md (round 2; findings-r1.md untouched), probe6.py, probe7.py, r2/ (probe, audit, selftest and comparison outputs)
verification: `M2/part-check.sh selftest` PASS 368/368; probe.py-probe5.py on the installed runner PASS (all as intended); probe6/probe7 run (T01-T03, T15-T17, T39, T40 show gaps); audit-only E, K, S, M, V2 CLEAN; V1 CLEAN on rerun with stable dispositions (first run caught dispositions mid-update); independence PENDING ind-12; per-log comparison with TOOL-PC-03 verified logs: all 46 identical, plus one new V1 log
risks: tar with more than one `-C` misses source roots (both runner versions; real bsdtar confirmed); `gtar` (installed) and `ditto` are outside the reader scope; the dispositions file changed during the review (40a5dd63 -> 0a0cea3c -> 3185f2ff)
questions_for_g: none
### Findings
1. Fixed (600-602, 1394-1395): exclusions at or above the root no longer count; Q01-Q03, P03, P22 flag; controls clean. Not blocking.
2. Fixed (1948, 1964): `find -d`, `-depth`, `-delete` disable prune; P08, P09, T04, T05, T37 flag. Not blocking.
3. Fixed (1800-1845, 810): git grep tree-ish, options and pathspecs; P04, P05, S01, S02, S05, T18, T20, T27 flag. Not blocking.
4. Fixed (811-813, 842, 1415, 1593-1594, 1646-1650): R02-R04, P06, P07, P10, P23, T07-T10 flag. Not blocking.
5. Fixed (2111-2123): Claude Grep/Glob are directory reads; P01, P02, T30-T32, T35 flag. Not blocking.
6. Fixed (1329-1330, 1383-1387, 1708-1709): unknown cwd is unverifiable; P17, P18. Not blocking.
7. Fixed for diff, cp, tar, rsync (1660-1681); du, git ls-files, zip documented out of scope. Not blocking.
8. Fixed (1354-1356): Q05 now real, own-area 0; the G1 probes are unchanged. Not blocking.
11. Fixed: 368 cases with positive and negative pairs; not yet pinned: items 13 and 14 and clustered `find` start options. Not blocking.
12. Fixed: checklist lines 9-15; line 15 still says "candidate". Not blocking.
13. New (811-812): ag `-A`/`-B`/`-C`, `--after`/`--before`/`--context` and `--color` swallow the pattern (T01-T03); ag is not installed here. Not blocking.
14. New (1658, 1695-1703): with more than one `-C`, tar operands are resolved only under the last one; T40 passes while real tar archives the fenced file. Not blocking.
15. New: `gtar -c`, `ditto`, `zip -r` and `scp -r` are not directory reads (T15-T17, T39); scope ruling for the coordinator. Not blocking.
16. New: `git grep <tree-ish>` enumerates the current disk, not the commit (the current-disk limit). Not blocking.
17. False positive: anchored rg globs after `cd` are flagged (1711-1717 keeps the old cwd); T13. Not blocking.
