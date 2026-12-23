## RESULT DESIGN-CHARGE-CONTINUITY
status: done
summary: The design note is at .plan/work/DESIGN-CHARGE-CONTINUITY/design.md. It has one rule table and 31 cases, covering every case in both Codex reviews plus window 22. Each case lists the evidence the Hub has and the expected rows and fees.
Core rule, part 1: a session ledger in the lifecycle state records, for the car's current Tesla session, the largest counter already counted in Hub rows, the latest counter, the last odometer per source class and whether the session fee has been charged. The hand-back leaves the ledger as it is. A drive, Disconnected, odometer movement (judged with a tolerance that depends on the source class) or a counter restart against the latest counter clears it.
Core rule, part 2: every record, at a window boundary or inside a window, starts from the ledger's amount when nothing has cleared the ledger, and counts the whole counter otherwise. Every close writes its peak back. The fee is decided once from the ledger and stored on the row, no longer inferred from the baseline.
Tasks in order: CC-1, the ledger and baseline rule (Opus, Tier B). CC-2, the fee read from a stored row column (Opus, Tier A, schema). CC-3, an end-to-end store test across a real hand-back (Sonnet, Tier B). Codex reviews each one.
changes: .plan/work/DESIGN-CHARGE-CONTINUITY/design.md, .plan/work/DESIGN-CHARGE-CONTINUITY/progress.md
verification: none (read-only design; only git show and git grep on main 836529ed and the parked branch)
risks: C30, a same-site unplug and replug in the gap with no counter restart and no movement, cannot be told apart from a continuation by anything the Hub records, so the rule treats it as a continuation (as R65 does within a window). TeslaMate's closed rows for the gap, imported when the window is rebound, are not read by the ledger, so a possible double count between the Hub's row and TeslaMate's is an existing import question. K_ODO_MIXED_KM = 1.0 km (the odometer tolerance between a full and a coarse source) is a chosen value; CC-1 checks it against the coarse sources' odometer step.
questions_for_g: none
### Findings
- Root cause: on main, three facts sit in the wrong places. The energy already counted comes from the parked snapshot's last counter instead of the peak. The same 0.1 km odometer tolerance applies to every pair of sources. The fee is inferred from the baseline. Each of the three rounds patched only the next record's opening.
- Window 22 (C01): expected A 0.64 with the fee, then B 8.92 with no fee: 9.56 kWh and £2 in total.
- Decisions for the lead's log: the ledger replaces R61a's energy baseline everywhere; K_ODO_MIXED_KM = 1.0 km; a first row of 0.00 kWh still takes the plug-in's fee; a confirmed counter restart inside a row gives that row the fee.
- The branch's hand-back event for idle vehicles is dropped, which also removes the catalogue reordering it caused.
