# M05-T02 round 5 evidence

Frozen hub: `fdf932b63ff03f3815f82ba0476a5e1342815ddb`, read only through git show, grep and ls-tree. The 23 bounded round-2 check items were applied under DEC-034; DEC-035 now supersedes the D1 removal choice in sheet d. Round-5 line references and dispositions are appended to `fix-log.md` and indexed in `round5-changes.json`. The other four sheets are unchanged. The all-sheet results below retain round-4 verification for those four sheets; the sheet-d results and hashes are refreshed from round 5. No builds, product tests or git writes were performed.

## Round-4 reproduction commands (all sheets)

- `PYTHONDONTWRITEBYTECODE=1 python3 -I -B .plan/work/M05-T02/sheetcheck.py .plan/work/M05-T02/areas.json` - PASS, TOTAL 0 on the final sheets.
- `PYTHONDONTWRITEBYTECODE=1 python3 -I -B .plan/work/CHK-M05-T02/nocode_check.py .plan/work/M05-T02` - completed, raw TOTAL 68; PASS after the individual dispositions below. This checker always exits zero on completion, so its exit code alone is not acceptance.
- `test -n "$(ls /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/)"` - PASS.
- `test -s /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/INDEX.md` - PASS.

## Method

The unchanged round-1 checker compares eight-token windows, including source comments and strings, with identifiers, numbers and individual punctuation case-folded. Markdown backticks do not break a run. Kept-name and Kept-value spans are excluded, and their identifier tokens are removed from both streams, possibly joining neighbours. Its fence scan reads the text-family FENCE regex, json-family FENCED list and part-check JSON_EXTRA deny list, outside the Kept names section.

The unchanged independent checker uses six-token code windows with comments stripped, twelve-character literals, five-token SQL windows and SQL-shaped lines. Kept spans are blanked and their identifier tokens removed. Comment-prose matches are an information stream. Source paths are the union of its independent gap paths and areas.json. Each raw match, including informational ones, is classified individually below; no thresholds or implementations changed.

The first round-4 fence pass found two overlapping fence matches for the newly named excluded fixture path in sheet d. That path now appears once in Kept names and is referred to by its declared alias in the body. Both checkers were rerun after this correction. Final counts below refer to those final bytes.

## Final hashes and eight-token checks

| Area | Sheet | SHA-256 | Hub files | Hub tokens | Sheet tokens | Shared runs 8+ | Fence hits |
|---|---|---|---:|---:|---:|---:|---:|
| d | d-rust-residue.md | aef1bff95c65289f6d8c59afa090bb1318e829bdbcc7bf1e185e1e1127b790d8 | 10 | 151518 | 2274 | 0 | 0 |
| 11 | 11-latest-position.md | 729c2a253d0ff55fab0612d4efc19648b31b736d851d3a72956d8da7374e50dd | 18 | 116854 | 7855 | 0 | 0 |
| b | b-cli-config.md | 9c46373adf1533db50fdc32f7bb9da51d3104a57b8bd860a8db245b190630a1c | 13 | 135559 | 3523 | 0 | 0 |
| e | e-stored-names.md | e68874cb0b26d28ef81d1b92a15c94cbb004cac72c60f228e91d98bf716889fe | 15 | 274163 | 3919 | 0 | 0 |
| 13 | 13-sync-pack.md | 70541a0c90f6e84cfb996c4e936b2fe1a6e327c514b2537189f08c5ab2be1a69 | 64 | 192367 | 13638 | 0 | 0 |

## Independent stricter checker

| Area | Runs 6+ raw | Literals 12+ raw | SQL windows 5+ | SQL-shaped lines | Comment runs raw | Real hits after triage | Untriaged |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| d | 0 | 4 | 0 | 0 | 0 | 0 | 0 |
| 11 | 11 | 10 | 0 | 0 | 0 | 0 | 0 |
| b | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| e | 4 | 14 | 0 | 0 | 0 | 0 | 0 |
| 13 | 11 | 12 | 0 | 0 | 2 | 0 | 0 |

The stricter checker reports 68 raw code/literal hits plus two informational comment matches. All 70 are classified below. There are no SQL hits, real copied-code hits or untriaged hits. Public templates and interoperability constants remain declared Kept names or Kept values. Raw output is retained in nocode-b.json, nocode-d.json, nocode-e.json, nocode-11.json and nocode-13.json. quote-triage.json binds all dispositions to the sheet and report hashes.

## Per-hit dispositions

| Area | Raw array and item | Sheet line | Class | Disposition |
|---|---|---:|---|---|
| d | literal_hits 1 | 123 | path | Name-policy test script path. |
| d | literal_hits 2 | 104 | path | Recovery test module path. |
| d | literal_hits 3 | 104 | path | Relative recovery test module path. |
| d | literal_hits 4 | 122 | generic phrase | Ordinary description of a temporary directory. |
| 11 | code_runs 1 | 233 | Kept name | Only comma separators remain from the declared observation field list. |
| 11 | code_runs 2 | 289 | path | Configuration guide reference. |
| 11 | code_runs 3 | 302 | path | Summary field-module reference. |
| 11 | code_runs 4 | 348 | path | Config test module qualification. |
| 11 | code_runs 5 | 348 | path | Second config test module qualification. |
| 11 | code_runs 6 | 353 | path | Storage test module qualification. |
| 11 | code_runs 7 | 353 | path | Second storage test module qualification. |
| 11 | code_runs 8 | 353 | path | Third storage test module qualification. |
| 11 | code_runs 9 | 354 | path | ID-counter test module qualification. |
| 11 | code_runs 10 | 354 | path | Imported-rows test module qualification. |
| 11 | code_runs 11 | 355 | Kept name | Only comma separators remain from the declared summary-test list. |
| 11 | literal_hits 1 | 304 | path | Summary test-module file path. |
| 11 | literal_hits 2 | 355 | path | Second summary test-module file path. |
| 11 | literal_hits 3 | 137 | generic phrase | Current rows as an ordinary data description. |
| 11 | literal_hits 4 | 142 | generic phrase | Missing-summary-statement description. |
| 11 | literal_hits 5 | 299 | path | Current-source worker test file path. |
| 11 | literal_hits 6 | 300 | path | Current-key test file path. |
| 11 | literal_hits 7 | 297 | path | Latest-position reader file path. |
| 11 | literal_hits 8 | 311 | path | Bounded-reader test file path. |
| 11 | literal_hits 9 | 297 | path | Reader file basename. |
| 11 | literal_hits 10 | 317 | path | Diagnostics module basename. |
| b | literal_hits 1 | 142 | path | Frozen-format module path. |
| b | literal_hits 2 | 141 | path | Name-policy test script path. |
| e | code_runs 1 | 139 | path | Auth state-test path after kept identifiers are dropped. |
| e | code_runs 2 | 151 | path | Same auth state-test path in overlap list. |
| e | code_runs 3 | 162 | path | Same auth state-test path in test reference. |
| e | code_runs 4 | 174 | path | Name-policy test script path. |
| e | literal_hits 1 | 64 | generic phrase | Compatibility as an ordinary property. |
| e | literal_hits 2 | 55 | generic phrase | History-only operation label. |
| e | literal_hits 3 | 54 | generic phrase | Preview-mode description. |
| e | literal_hits 4 | 138 | path | Credentials test file path. |
| e | literal_hits 5 | 139 | path | Auth state-test file path. |
| e | literal_hits 6 | 174 | path | Name-policy test script path. |
| e | literal_hits 7 | 169 | path | Recovery test file path. |
| e | literal_hits 8 | 169 | path | Relative recovery test file path. |
| e | literal_hits 9 | 50 | generic phrase | Stored-token description. |
| e | literal_hits 10 | 78 | generic phrase | Data-directory description. |
| e | literal_hits 11 | 53 | generic phrase | Current-key description. |
| e | literal_hits 12 | 50 | generic phrase | Previous-generation description. |
| e | literal_hits 13 | 50 | generic phrase | Credential-generation description. |
| e | literal_hits 14 | 50 | generic phrase | Previous-generation noun phrase. |
| 13 | code_runs 1 | 7 | Kept name | Comma separators left by declared path aliases. |
| 13 | code_runs 2 | 588 | Kept name | Parentheses and separators left by declared staging kinds. |
| 13 | code_runs 3 | 595 | Kept name | Comma separators left by declared physical table vocabulary. |
| 13 | code_runs 4 | 606 | Kept name | Comma separators left by declared delta row vocabulary. |
| 13 | code_runs 5 | 628 | Kept name | Comma separators left by the declared write-order field list. |
| 13 | code_runs 6 | 650 | Kept name | Comma separators left by the declared nine patch fields. |
| 13 | code_runs 7 | 798 | Kept name | Comma separators left by projected table names. |
| 13 | code_runs 8 | 1148 | generic phrase | Enumeration of supported schema versions. |
| 13 | code_runs 9 | 1220 | generic phrase | Supported schema version reference. |
| 13 | code_runs 10 | 1235 | generic phrase | Schema version list in the path table. |
| 13 | code_runs 11 | 1273 | path | Qualified Rust test module reference. |
| 13 | literal_hits 1 | 784 | generic phrase | Compatibility as an ordinary property. |
| 13 | literal_hits 2 | 719 | generic phrase | Charging-process description. |
| 13 | literal_hits 3 | 1165 | path | Projection test module file path. |
| 13 | literal_hits 4 | 1165 | path | Additional schema test-module file path. |
| 13 | literal_hits 5 | 1165 | path | Additional schema test-module file path. |
| 13 | literal_hits 6 | 624 | generic phrase | Metadata-value description. |
| 13 | literal_hits 7 | 1023 | generic phrase | Root-witness description. |
| 13 | literal_hits 8 | 1102 | generic phrase | Target-admission description. |
| 13 | literal_hits 9 | 813 | generic phrase | Affected-row count description. |
| 13 | literal_hits 10 | 813 | generic phrase | Singular affected-row description. |
| 13 | literal_hits 11 | 1133 | generic phrase | Durability fault description. |
| 13 | literal_hits 12 | 1288 | generic phrase | Private-staging description. |
| 13 | comment_prose_runs_info 1 | 835 | generic phrase | Standard timestamp unit and epoch reference. |
| 13 | comment_prose_runs_info 2 | 1060 | generic phrase | IEEE floating-point format terminology. |

## Frozen source verification

- b1 to b3: dispatch 276-288 and direct config load 607; source-check 35-44 and 104; report test 133-134; macOS dispatch test 610-641. Production loader references were searched across the frozen src tree, including config 1994, dispatch, control, migration and the launch-agent reader 473. The once-per-process rule covers the complete list.
- d1 to d4: excluded fixture 37; parity 18-19, 59-65, 86-196 and 487-516; password parsing in direct/tests.rs 103-119. DEC-035 supersedes the former removal choice: keep the report and every supporting type and constant, refusal and importer boundaries, frozen-key digest case and both allow entries. The existing serialisation-name test retains its report assertions and proves the encoded field name equals the frozen constant; a production-use scan is no longer required. The evidence-only display-test claim and the password refusals stay intact.
- e1 to e3: name-policy milestones and allow entries; key module 145-221 and commit 322-328. Replacement and removal have no guard argument; DEC-034 therefore confines name migration to service start. Success removes previous only when the swap created one.
- 11-1 to 11-5: storage test 1944-2164; directory validation 280-319; config 1756-1772 and 1924-1932; catalogue admission 620-638, migration 3-28 and store version admission 3-23; storage error template 124. The future-version refusal and source-kind lookup pins are included.
- 13-1 to 13-8: public contract closure field and profile compatibility field; importer signer calls 1343 and 1697, manifest delegation 19; update validation 987-1000 and text rules 166-170, 187-190; schema tests at contracts 262/266 and core 12/863; VIN classification 73-97; constructor call search across production src. The staging-heading split adds no behaviour.

Additional fragment check: all three preserved refusal/mismatch templates were extracted from the frozen source and checked byte-for-byte within Kept names. Outside that section, none is reproduced even after punctuation and quoting are removed. The old mismatch fragment-construction phrase and both copied closure phrases are absent. The changed lines were also read for short quoted fragments, independently of token exclusions. No template is reconstructed in the body.

## Raw-report hashes

- d: `32acfefbe3a92ae08f52d2970c441ec024330f055eaac096882681a9deafeed2`.
- 11: `b3cd12b0a530d8a109d3c7568336150535134752cedff0df300880f8075c8cc4`.
- b: `3977a9032b4442d9d8afad23c3b0adb01d037c76be423b057d530d8ac4e89712`.
- e: `307ed0dff0e26cbe25a369c1c119695124fafc5e94fb0807b60b125046418ff0`.
- 13: `a6ae2629e132b3462e79e36c0349fd05598a6166675057a525427d85753b54c6`.

## Disposition and handover limits

All 23 round-4 items have fixed dispositions and final sheet lines in fix-log.md. The table-text decision remains not ready under DEC-033, and its block was left byte-for-byte unchanged. Its two options, eleven tables and client-evidence prerequisite remain documented. No clean writer was briefed, no implementation was made and no independent manager acceptance is claimed.

Recommended M05-T03 order: d, 11, b through M05-T05, e, then 13. Work one area at a time after overlapping writers close. Sheets b, d, e and 11 are ready for manager acceptance and M05-T03 preparation. Area 13 waits for its DEC-033 ruling on client table-text checks, structural versus text verification, pack/digest compatibility, pinned tests and the G2-5/M07 tie.

Gap-list corrections remain: b already has the former schema-flag alias but lacks the verb/table aliases; d retains production evidence users despite its report having none, with the protected fixture excluded; e includes own-login keys, the interop example and M02-T08; area 11 uses a single schema floor and the corrected reader/mirror paths; area 13 has an additional changed-set writer neighbour and distinct published versus hub-copy line counts. The round-4 fixes further correct loader, signer and constructor caller inventories.

Receipt consistency validation: PASS for all 23 item rows, all 70 unique raw/informational dispositions, raw-report hashes, final sheet hashes, item line references and INDEX hashes. The same isolated Python invocation checked each disposition against its raw array ordinal and final sheet line.


## Round-5 verification (sheet d only)

- `PYTHONDONTWRITEBYTECODE=1 python3 -I -B .plan/work/M05-T02/sheetcheck.py .plan/work/M05-T02/areas.json d` - PASS, TOTAL 0: shared runs 0, fence hits 0; 10 Hub files, 151518 Hub tokens, 2274 sheet tokens, 122 kept identifier tokens.
- `PYTHONDONTWRITEBYTECODE=1 python3 -I -B .plan/work/CHK-M05-T02/nocode_check.py .plan/work/M05-T02 d` - completed, raw TOTAL 4: code runs 0, literals 4, SQL windows 0, SQL-shaped lines 0, informational comment runs 0; PASS after the four individual dispositions above. The independent checker used 1957 sheet tokens and 88 kept spans. Its exit status alone is not acceptance.

The four raw literal hits are unchanged in identity, length, source and sheet line: literal 1 is the name-policy script path (line 123, 39 characters); literal 2 is the recovery test module path (line 104, 37 characters); literal 3 is its relative module path (line 104, 28 characters); literal 4 is ordinary temporary-directory prose (line 122, 19 characters). Each has its own row above and in `quote-triage.json`. There are 0 real hits and 0 untriaged hits. Checker code and exclusions were not changed.

Frozen source verification for DEC-035: `IMP/parity.rs` lines 18 to 196 defines the retained report, types, ledger constants and refusal; `IMP/importer.rs` lines 106 to 112 retains its report method. `NAMES` lines 39 to 42 pins the key digest; lines 119 to 130 constructs and serialises the report, looks up the frozen key, asserts a false boolean and excludes the neutral spelling. Both allow entries remain at `scripts/name-policy/allow.json` lines 229 to 254 with a limit of one and the same expiry. These are source inspections, not executed product tests. Sheet lines 88 and 119 require that existing serialisation-name test to keep its report assertions. No D1 deletion is specified.

Scope and receipt validation: the other four sheet hashes match the round-4 receipt; their content and all DEC-033 text are unchanged. Sheet d has no remaining D1 (b) choice or production-use-scan requirement. The d1 fixture exclusion, d3 evidence-only display claim and d4 empty/NUL/line-break refusals remain. INDEX and quote-triage hashes bind to the final sheet bytes and updated raw d report. The recommended order stays d, 11, b through M05-T05, e, 13, one area at a time. Area 13 remains not ready under DEC-033.
