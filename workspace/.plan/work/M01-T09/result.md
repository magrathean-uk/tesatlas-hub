## RESULT M01-T09
status: done
summary: Rulings 1-5 applied. Spelling floor removed; JS calls use their own literal workdir (paths too); any unparsed Codex or Claude call shape is unverifiable. Reused the failed attempt's patch and S/M dispositions after review, then closed its two gaps in round 3b.
  New hashes: runner ae7dc0e9ad02e3f6b926dc53b75da945aa65e326441f59c2e22cfa4b7d471394, dispositions 0e8ed111fe7c04f37bbd39caf59ae2a86ed4d9de27d592f030fc24f8baa72f83 (1,384 entries), checklist dd4ec436225765db4d177368820cd34f9975ff0bf7297a0fe73f8728304132c6.
  Selftest 158 cases: the 133 earlier with identical results, plus S17, S18, S23, S24, and the shape, workdir and control cases. No possible read.
changes: LAB/v7/G2-4/M2-prep/part-check.sh, part-check-dispositions.json, part-checklist.md (each written as .new, then mv, guarded on the live hash); part-check-logs/M01-T09/r3/ (patch_r3b.py, add-t09r3b-v2-dispositions.py, check_v2.py, update_checklist.py, verify and selftest outputs, rollback/, rollback-r3/); .plan/work/M01-T09/notes.md, evidence.md
verification: bash -n on each new runner pass; Done-when chain on the live files rc 0 (selftest 158/158, E, K, S, M AUDIT-ONLY CLEAN); the 3b cases grafted onto runner 6143df695594: the 6 detection cases miss there (gaps real), the 2 controls pass; hit lines vs round 2: 0 removed, log hashes unchanged; V2 audit rc 1 as before, open 121, the same lines as round 2; dispositions additive (prefix identical).
risks: With no floor, any `*` that could stand for a fenced name hits, so future writer logs (V1) need more dispositions. Codex calls to tools outside CALL_SHAPES (MCP, sub-agents) are unverifiable per call. | Round-3b changes (Claude shapes, JS path arguments) had no independent review; the selftest and the 5 clean or baseline audits are the only evidence. | JS write_stdin still uses the turn cwd, and JS path arguments are recognised by the `path` and `file_path` keys only.
questions_for_g: none
### Findings
| Part | New hit lines | Records | Entries by class |
|---|---|---|---|
| E | 0 | 0 | - |
| K | 0 | 0 | - |
| S | 3 | 1 | resolved-safe 1 (rg over `inputs/*`, approved inputs only) |
| M | 381 | 15 | resolved-safe 13, path-mention 3, guard-literal 1 |
| V2 | 23 | 6 | resolved-safe 13 (5 `rg --files` name listings, 1 shasum over approved inputs) |
- Round 3b adds no hit line over round 3 in any part. Audit totals (dispositioned/open): E 74/0, K 21/0, S 7,786/0, M 1,756/0, V2 23/121.
- Detail: .plan/work/M01-T09/notes.md (Round 3) and evidence.md (Round 3).
