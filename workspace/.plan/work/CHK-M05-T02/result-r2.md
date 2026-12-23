## RESULT CHK-M05-T02
status: done
summary: Round-2 check done; all five sheets are fix-needed, but every remaining item is a bounded text edit and only e-3 needs a choice between two options. 60 of 63 active round-1 items are fixed, 3 are partial (b-9, 11-7, 13-15), none regressed; D6 is dropped (DEC-032) and 13-5 is deferred (DEC-033). Both checkers give 0 real hits on all five sheets after Kept-name and Kept-value exclusion and triage. Three cases of copying below the checkers' thresholds are counted as fix items (b:130, 11:248, 13:801-802). Area 13 stays not ready until STOP-13-5 is ruled.
changes: .plan/work/CHK-M05-T02/check.md (rewritten; round 1 kept as check-r1.md); new files in .plan/work/CHK-M05-T02/r2/: evidence.md, subbrief.md, nocode-{b,d,e,11,13}.json, item-{b,d,e,11,13a,13b}.md
verification: nocode_check.py on all five sheets ran, raw TOTAL 68, 0 real after triage (r2/evidence.md); sheetcheck.py PASS TOTAL 0; sheet SHA-256 values match INDEX.md; test -s check.md PASS
risks: e-3, rule 10 (sheet line 61) completes the migration at a key mutation, but the key-mutation functions take no guard, contradicting the sheet's own guard rule and going beyond DEC-032; the recommended fix is to drop it. The M05-T05 files line (milestone:66) lacks config.rs, config/tests/n1.rs and the two guides that sheet b puts in scope. The checkers cannot see verbatim text split into short fragments (11:248), so the manager's acceptance diff check should look for it.
questions_for_g: none
### Findings
Verdicts:
- b fix-needed (3 items)
- d fix-needed, wording only (4 items)
- e fix-needed (3 items)
- 11 fix-needed (5 items)
- 13 fix-needed (8 items, plus 13-5 deferred)

Checker counts, raw (runs / literals / SQL), all 0 after triage:
- b 1/2/0
- d 0/4/0
- e 4/14/0
- 11 11/11/0
- 13 11/10/0
- sheetcheck: 0 for all five

Changes to user-visible behaviour (U) or persisted data (P); nothing touches an owner-protected file:
- b: verb and config-table aliases with fixed warnings (U); a file with both tables is refused by a new error (U); one warning per process (U); aliases removed a release later (U)
- d: D1 (b) drops PARITY_PRESERVED_KEY, its digest case and two frozen-history entries (P)
- e: rename at service start with coalescing (P); new AmbiguousKeyFileNames refusal (U, P); removal can refuse (U, P); differing marker pair keeps the gate closed (U, P); frozen-format constants need digest rows (P); reverse-rename rollback (U, P); migration at key mutation (P, beyond DEC-032)
- 11 and 13: none new

Fix items (sheet line: required change):
- b1 130: put both migrate refusal texts in Kept names, reword, name the macOS test
- b2 66/150/183: state the schemaSetLabel null case
- b3 86-87/149: correct the load_with_digest/load caller list
- d1 42: name the excluded fixture
- d2 34-36/49/72: give the fate of the refusal and ledger items under D1 (b)
- d3 58/82: narrow the display-test claim
- d4 68: add refusal of empty and NUL lines
- e1 32: remove deprecated-alias and G2-9
- e2 50: qualify "removes previous"
- e3 61/74/86: drop "or key mutation", or add a guard parameter
- 11-1 324: correct the test range; add the SCHEMA_VERSION+1 and kind-binding pins
- 11-2 129: refuse . and .. components
- 11-3 244: InvalidImportSourceKey is its own variant
- 11-4 286: version 0 applies only to an unmarked empty database
- 11-5 248: put the full key-mismatch template in Kept names
- 13-1 801-802: cite the contract closure field and reword
- 13-2 1087: fix the manifest caller
- 13-3 691: say non-empty
- 13-4 1165: add four test carriers
- 13-5 497: split the heading
- 13-6 630: say an unlisted WMI gives no VIN facts
- 13-7 805: fix the 1.3 client wording
- 13-8 1071: complete the `new` callers

STOP-13-5 (deferred under DEC-033): the ruling must settle five points:
- client table-text comparison evidence
- option (a) or (b), and the inventory rules under (a)
- whether existing packs and digests stay stable
- what happens to the tests that pin the table text
- the G2-5/M07 tie and the handover point

Manager item: widen the M05-T05 files line at milestones/M05-independence.md:66.
