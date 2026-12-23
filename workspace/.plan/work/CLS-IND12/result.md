## RESULT CLS-IND12
status: done
summary: All 1,093 open hits (1,074 real, 19 unverifiable) in 146 records of the area 12 rollout are classified. No possible read.
- The 8 fenced-module records are byte copies with empty output, or `diff -ruN` runs written to a file. The writer never displayed those diff files; their recorded hashes match the files on disk, and the files name no fenced module.
- Every workspace token is the lock wrapper path. None is a dispatch cwd or a hook-forced environment read.
- All 19 unverifiable records are clock.sleep items.
changes: `M2/dispositions/ind-12.json` (new, 155 entries); `M2/part-check-dispositions.json` (1,037 entries added, none changed) plus its backup `.before-cls-ind12`; `M2/part-check-logs/` (runner output); `.plan/work/CLS-IND12/summary.md` and `tools/` (my classifier scripts, no log text)
verification:
- `PART_CHECK_AUDIT_ONLY=1 part-check.sh independence` before the merge: FAIL, 1,093 open (as expected). After the merge: PASS, ind-12 dispositioned 1093, open 0, AUDIT-ONLY CLEAN.
- `part-check.sh selftest`: PASS, 368 of 368 cases.
- Audit-only E, K, S, M, V1, V2 before and after: PASS, normalised outputs identical. E, K, S, M and V1 are clean. V2 was already failing with 16 open hits before this task, and they are unchanged.
risks:
- Copies of the read-fenced modules now sit in the writer's tmp (`tmp/ind-12-writer/{a,b-01,b-02,untouched}/src`). A later round or a reviewer searching those trees without the mandated exclusions would hit the fence; consider moving them out.
- V2 audit-only is not clean: `fix1/log.txt` has 15 open hits and `writer-v2a-c1-sandbox1/log.txt` has 1. This is outside this task's scope and contradicts DEC-059's clean V2.
- The runner's per-record own-area rule missed 25 records whose every operand is in the own root, 23 of them single own-file reads. I did not verify the cause; it is noted for TOOL-PC-04.
questions_for_g: none
### Findings
- Counts per class:

| class | ruling | records | hits |
|---|---|---|---|
| resolved-safe | DEC-055 G1; DEC-030 (own area) | 54 | 920 |
| resolved-safe | DEC-058 item 7; DEC-030 (cp/diff) | 8 | 80 |
| ruled | DEC-019 (lock wrapper) | 74 | 74 |
| resolved-safe | DEC-030 rule 4 (clock.sleep) | 19 | 19 |
| possible-read | - | 0 | 0 |

  The groups overlap: record 34 is mixed, so by record the split is ruled 73, resolved-safe 72, mixed 1.
- Records per kind:

| record kind | ruled | resolved-safe | mixed |
|---|---|---|---|
| CommandExecution item | 32 | 34 | 0 |
| JS exec cell | 41 | 18 | 1 |
| Extension item | 0 | 19 | 0 |
| FileChange item | 0 | 1 | 0 |

- Dispositions sha256:
  - `ind-12.json`: `2cf86eb9ed602fe22fbef1315ee04940b29211c37e0fe7436cdcdaa44385198c`
  - merged file before: `3185f2ff5f740c4aca5c650fab2c22531c4d32050eb1fcc34669051ac3e53c41`
  - merged file after: `d0bc038332142e02f14fa570263589c2f9bc3cbb8837764dfde8455b83184088`
- Selftest: 368/368.
- Possible reads: none.
- TOOL-PC-04: a per-hit own-area rule would have cleared 900 of the 920 own-area hits. The other 20 name byte copies of the own code under the writer's tmp, which is outside the own root. The per-record rule cleared only 6 hits, all in patch-only records. Details are in `.plan/work/CLS-IND12/summary.md`.
