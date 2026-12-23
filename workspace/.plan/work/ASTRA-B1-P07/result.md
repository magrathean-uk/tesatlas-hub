## RESULT ASTRA-B1-P07
status: done
summary: Wrote the part 07 verdict file: four pull requests (#21 land, #30 land, #44 hold, #47 land-with-change), four issues, four questions and the PROOFS block. The lifecycle, storage and sync code is unchanged between deb0b194 and 259bf7dd, so all four defects are still on main. Every pull request merges cleanly on main. #21 with #44, and #30 with #47, conflict only where both append tests at the end of the same test file.
changes: ~/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/part-07.md (162 lines); progress at hub/.plan/work/ASTRA-B1-P07/progress.md
verification: none (read-only: git show, diff and merge-tree checks, gh reads; no builds or tests)
risks: #44 as written would likely leave many real drives with no distance where Fleet polls and live-stream frames mix; Sentry's review of #44 flags the same problem. #13 (double-counted charge energy) is still unfixed and needs the same same-class rule.
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
|---|---|---|---|
| #21 | medium | land | Checks each start value (odometer, position, battery) by its own existing timestamp; correct, local, no new stored fields. |
| #30 | low | land | Caps charge duration at the existing 32,767-minute limit, as drives already do. |
| #44 | medium | hold | Treats any fall from a full poll to a coarser stream reading as a wrong reading, so the drive's distance becomes unknown; it also changes the existing ST77 test's expectation. Lead rule needed: compare only same-class readings, then measure on a copy of a lab Hub's data. |
| #47 | medium | land-with-change | Change `level >= before` to `level > before` at pr/47 src/runtime/lifecycle/drive_and_charge.rs:2145, to match the after-gap rise rule at src/runtime/lifecycle/state_and_updates.rs:350-357. |
Issues: #11 not a defect (owner ruling: gaps stay separate sessions, joining is a later repair routine); #12 fix before 1.0 (via #44 once released from hold); #13 fix before 1.0 (needs a durable provisional-reset change); #14 fix before 1.0 (lands with #47). None must be fixed before the Hub goes on the owner's Mac, because raw observations stay as received and history can be recomputed.
Questions: the part's three questions were already answered by the owner (continuity, the next-reading rule, follow-up scope). One new rule is for the lead, not G: a precision difference between a full poll and a coarser stream reading is not a wrong reading, so the next-reading rule applies only within one source class.
PROOFS lines: 21 (lib=astra_p07_f03_, lib=runtime::lifecycle::drive_tests::), 30 (lib=astra_p07_f06_), 47 (lib=astra_p07_f05_, lib=runtime::lifecycle::charge_tests::).
