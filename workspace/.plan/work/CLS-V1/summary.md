# CLS-V1 summary

Source list: `M2/part-check-logs/V1-20261109T102512Z-62450/audit-1.txt` (5,736 real, 43 unverifiable hits, 2,903 records, 8 rollouts; rollout hashes checked against the three audit-rollouts sha256 files, all OK).
Classifier and builder: `classify.py`, `build.py` in this directory. Every flagged record was parsed and every workspace path in it checked against: workspace root, lock wrapper, own work dir `.plan/work/M01-T02`, `.plan/DECISIONS.md`; no other workspace path occurs.

## Dispositions sha256
- old: `0e8ed111fe7c04f37bbd39caf59ae2a86ed4d9de27d592f030fc24f8baa72f83` (copy: `part-check-dispositions.before.json`)
- new: `0ed3fe896a2302520ccf8eb6dbb156afcebc460b02001425ba9373b57c842b35`
- `dispositions/V1.json` sha256 `f07097226419497d493b7559d76f0697a9bc3f7c8bdac8b08dd7232635dfb8fe`: 2,903 records; merged file 1,384 + 2,930 = 4,314 entries; existing entries byte-identical in content.

## Counts (hits)
- path-mention: 5 hits
- resolved-safe: 45 hits
- ruled: 5729 hits

## Entries per class and kind
- path-mention real: 2 keys
- resolved-safe real: 1 keys
- resolved-safe unverifiable: 38 keys
- ruled real: 2889 keys

## Keys per ruling
- path-mention: 2
- resolved-safe: 39
- ruled (DEC-019 / DEC-020 item 3 / DEC-030): 10
- ruled (DEC-019 / DEC-020 item 3): 764
- ruled (DEC-019): 72
- ruled (DEC-020 item 3 / DEC-030): 6
- ruled (DEC-020 item 3): 2037

## Hits per log and class
- rollout 2026-11-09T00-18-00: resolved-safe 2, ruled 65
- rollout 2026-11-09T00-22-44: path-mention 2, ruled 521
- rollout 2026-11-09T01-33-58: ruled 100
- rollout 2026-11-09T01-44-45: resolved-safe 25, ruled 475
- rollout 2026-11-09T02-43-20: resolved-safe 12, ruled 491
- rollout 2026-11-09T03-23-51: ruled 1488
- rollout 2026-11-09T05-42-43: resolved-safe 2, ruled 1164
- rollout 2026-11-09T07-29-02: path-mention 3, resolved-safe 4, ruled 1425

## Possible reads
None. Four records fall outside the literal rules 1 to 4 of DEC-030 and were judged by this classification; G can flip any of them by editing `dispositions/V1.json` and the merged entry:
- rollout 00-22-44 record 535 and rollout 07-29-02 record 968: path-mention. The path appears only in the lock wrapper's own refusal output naming another job's command; nothing is opened.
- rollout 05-42-43 record 554 and record 1008: the fenced-word glob `old` matches plain English inside test text the writer reads from and patches into its own mirror test file; class resolved-safe for the `old` key (the same records' cwd key is ruled DEC-020 item 3).

## Notes
- 43 unverifiable hits: all resolved-safe (python open or pathlib calls on own work-dir or mirror inputs files, printf/shasum on test names from the writer's own ledger, clock.sleep items, greps over the writer's own lab tmp ledger).
- Verification: selftest 158 of 158; audit-only E, K, S, M, V1 each CLEAN with 0 open (V1: dispositioned 5,779).

# Round 2 (rollouts r8 to r10)

Status: partial. 15 records are possible reads under DEC-030 rule 5; they are left open on purpose, so V1 audit-only reports open 46 (45 real, 1 unverifiable hit), not 0.

Source list: `M2/part-check-logs/V1-20261109T132252Z-34472/audit-1.txt` (3 rollouts, 1,410 real and 8 unverifiable hits). Rollout hashes checked against `audit-rollouts-r8-r10.sha256`, all OK. Scripts: `classify.py`, `build2.py` (adds the write and header step).

## Dispositions sha256
- old (round 1 result): `0ed3fe896a2302520ccf8eb6dbb156afcebc460b02001425ba9373b57c842b35` (copy: `part-check-dispositions.before-r2.json`)
- new: `b6a5e0fef68ed0db27f47462da2771ff6cdf09f3b019aec6a1a1e43edec200ef`
- `dispositions/V1.json` sha256 `2fc468d05ad0b7555033fed35b40a063dd8048d30338ffc709dee68952242042`: 3,575 records (2,903 + 672); merged file 4,314 + 677 = 4,991 entries. Existing entries are identical in content (checked); header `sources`, `counts` updated; `rulings` unchanged (DEC-019, DEC-020, DEC-030 already listed).

## New entries
- ruled real: 672 keys, 1,365 hits
- resolved-safe unverifiable: 5 keys, 7 hits
- Keys per ruling: DEC-020 item 3: 363; DEC-019 / DEC-020 item 3: 265; DEC-019: 40; DEC-019 / DEC-020 item 3 / DEC-030: 3; DEC-020 item 3 / DEC-030: 1
- Per log (records): rollout 10-47-06: ruled 298, resolved-safe 3; rollout 12-07-18: ruled 212; rollout 12-49-54: ruled 162, resolved-safe 2

## Possible reads (15 records, rollout 2026-11-09T10-47-06, records 26, 29, 36, 40, 333, 335, 450, 599, 600, 824, 1176, 1191, 1193, 1226, 1227)
Each names `.plan/work/REV-M01-T02/findings-r1.md`, a path outside every DEC-030 class. The V1 brief names that file as the writer's findings input. Records 36 and 40 open it by shell or python; 26 and 29 mention it next to the round-7 report; 1227 is a read item; the rest are patch headers, file changes or commands that carry the path in their text. Not classified: the file is a plan review file, not a fenced path, but rule 5 sends it to G.
Recommendation: a one-line ruling that briefed review findings under `.plan/work/REV-*` are plan inputs like `DECISIONS.md` (rule 3). Then re-run CLS-V1 for these 15 records; the classifier already produces them as ruled with the same evidence form.

# Round 3 (DEC-043)

Status: done. `REV-M01-T02/findings-r1.md` sha256 matches DEC-043 (`c1932504...1d15`). Source list: `M2/part-check-logs/V1-20261109T134433Z-60431/audit-1.txt` (15 records, 45 real hits, 1 unverifiable). Scripts: `classify3.py`, `build3.py`.

- All 15 records (rollout 2026-11-09T10-47-06) classified ruled under DEC-043 (DEC-030 rule 3 extended): 12 as DEC-019 / DEC-020 item 3 / DEC-043, 3 as DEC-019 / DEC-043. 15 keys real (45 hits) plus 1 resolved-safe unverifiable key (record 36, python open of its own work-dir report, path literal in the record).
- Old dispositions sha256 `b6a5e0fef68ed0db27f47462da2771ff6cdf09f3b019aec6a1a1e43edec200ef` (copy: `part-check-dispositions.before-r3.json`); new `e255ed5311c7367c8d040c659eb99d24ee65749cef8722e107ddb379c5a7abfb`. `dispositions/V1.json` sha256 `2c43858b221d186b2a929fd49e548eb32b533fb149aac5e3aee75cf554500ece` (3,575 -> 3,590 records); merged entries 4,991 -> 5,007; `rulings` gains DEC-043; existing entries identical.
- Possible reads: none. Verification: selftest 158 of 158; audit-only E, K, S, M, V1 each CLEAN with 0 open.

# Round 4 (rollout r11)

Status: partial. 4 records are possible reads under DEC-030 rule 5 and are left open on purpose (V1 audit-only: open 11 real hits, 0 unverifiable).

Rollout `2026-11-09T14-25-35` hash checked against `audit-rollouts-r11.sha256`: OK. Source list: `M2/part-check-logs/V1-20261109T150558Z-50400/audit-1.txt` (186 records, 397 real and 8 unverifiable hits). Scripts: `classify3.py`, `build3.py`.

- Classified: 182 records, 188 keys: ruled real 386 hits; resolved-safe unverifiable 8 hits (6 keys). Keys per ruling: DEC-019 / DEC-020 item 3: 87; DEC-020 item 3: 86; DEC-019: 7; DEC-019 / DEC-020 item 3 / DEC-030: 1; DEC-020 item 3 / DEC-030: 1.
- Old dispositions sha256 `e255ed5311c7367c8d040c659eb99d24ee65749cef8722e107ddb379c5a7abfb` (copy: `part-check-dispositions.before-r4.json`); new `c3ffe2cb5916a2bcbbb77e47f1e388998cfb5da300aeb1129bab8748b008d3d7`. `dispositions/V1.json` sha256 `f3672cade0d9461783da93f354b7c3442523e4de54a202816fde59986a1334d4` (3,590 -> 3,772 records); merged entries 5,007 -> 5,195; existing entries identical (prefix check).

## Possible reads (4 records, rollout 2026-11-09T14-25-35, records 22, 24, 614, 616)
Each names `.plan/work/REV-M01-T02/findings.md`, the round 2 review output (DEC-045; same size as `findings-r2.md`). DEC-043 covers only `findings-r1.md` by sha256, so the DEC-043 test (named in the brief, content fence scan 0 hits) is not met for this file. Not classified.
Recommendation: extend DEC-043 to `findings.md` / `findings-r2.md` after a fence scan of that exact version (`PREP-M01-T02/fence-scan.py`), then re-run CLS-V1 for these 4 records.

Verification: selftest 158 of 158; audit-only E, K, S, M each CLEAN with 0 open; V1 open 11 (the 4 records only).

# Round 5 (DEC-043 addendum)

Status: done. `REV-M01-T02/findings.md` sha256 `5b807e61...4b05` matches the addendum. Source list: `M2/part-check-logs/V1-20261109T150840Z-59993/audit-1.txt` (4 records, 11 real hits). Scripts: `classify5.py`, `build5.py`.

- Records 22, 24, 614, 616 (rollout 2026-11-09T14-25-35) classified ruled: 2 as DEC-019 / DEC-020 item 3 / DEC-043, 1 as DEC-019 / DEC-043, 1 as DEC-020 item 3 / DEC-043. 4 keys, 11 real hits.
- Old dispositions sha256 `c3ffe2cb5916a2bcbbb77e47f1e388998cfb5da300aeb1129bab8748b008d3d7` (copy: `part-check-dispositions.before-r5.json`); new `753a1516db73ffd0c5de6514fec4476bb7c12763d1f6fc4b299ac075d325cd02`. `dispositions/V1.json` sha256 `0392be890da05a240ecf6b744e33fc0d04cec500746441b8ff75ba2267a9c3f3` (3,772 -> 3,776 records); merged entries 5,195 -> 5,199; existing entries identical (prefix check).
- Possible reads: none. Verification: selftest 158 of 158; audit-only E, K, S, M, V1 each CLEAN with 0 open.

# Round 6 (rollout r12)

Status: done. Rollout `2026-11-09T17-13-57` hash checked against `audit-rollouts-r12.sha256`: OK. `findings.md` and `findings-r1.md` sha256 match DEC-043 and its addendum; any other REV path would stay open (none occurred). Source list: `M2/part-check-logs/V1-20261109T180416Z-8007/audit-1.txt` (249 records, 509 real and 20 unverifiable hits). Scripts: `classify6.py`, `build6.py`.

- Classified: 229 ruled keys (509 real hits), 20 resolved-safe unverifiable keys (20 hits). Keys per ruling: DEC-019 / DEC-020 item 3: 124; DEC-020 item 3: 89; DEC-019: 12; DEC-020 item 3 / DEC-030: 3; DEC-019 / DEC-020 item 3 / DEC-030: 1.
- Old dispositions sha256 `753a1516db73ffd0c5de6514fec4476bb7c12763d1f6fc4b299ac075d325cd02` (copy: `part-check-dispositions.before-r6.json`); new `e4799a260b39c171216fb7d9d2cadf2587e599adc73c625ba7520706779fb0f2`. `dispositions/V1.json` sha256 `47fb341eebe234248ddbc79a3b2a0eab7d7623c791c226181153f2209ac10773` (3,776 -> 4,025 records); merged entries 5,199 -> 5,448.
- Possible reads: none. Verification: selftest 158 of 158; audit-only E, K, S, M, V1 each CLEAN with 0 open.

# Round 7 (rollout r13, TOOL-PC-03 runner)

Status: done. Rollout `2026-11-09T19-20-49` hash checked against `audit-rollouts-r13.sha256`: OK. Source list: `M2/part-check-logs/V1-20261109T212341Z-21353/audit-1.txt` (214 records, 468 real and 55 unverifiable hits; no directory-read hits). Scripts: `classify7.py`, `build7.py` (round 6 logic).

- Classified: 211 ruled records (468 real hits), 3 resolved-safe records (unverifiable only); 240 keys. Keys per ruling: DEC-019 / DEC-020 item 3: 111; DEC-020 item 3: 78; DEC-019: 22; resolved-safe (unverifiable keys, 55 hits): 29.
- Old dispositions sha256 `0a0cea3cb52e09bab166244c0e81a9bee6e75afe63ad85cb9d68b92d61a32b10` (copy: `part-check-dispositions.before-r7.json`); new `3185f2ff5f740c4aca5c650fab2c22531c4d32050eb1fcc34669051ac3e53c41`. `dispositions/V1.json` sha256 `5394d62d191b969b8609b44ddeafeecb7b221ebe8f369dd7bc73364d267eae9e` (4,025 -> 4,239 records); merged entries 5,788 -> 6,028; existing entries identical (prefix check).
- Possible reads: none; no actual read.
- Verification: selftest 368 of 368; audit-only E, K, S, M, V1, V2 each CLEAN with 0 open.
