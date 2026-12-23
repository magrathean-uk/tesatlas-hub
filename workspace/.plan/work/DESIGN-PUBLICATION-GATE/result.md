## RESULT DESIGN-PUBLICATION-GATE
status: done
summary: F2: the hand-back publication runs in three phases. A short gated check first, then a build with no gate (decode, plan, repair layer, digest, pack verification, packs, delta), then a short gated final step. The final step rereads a "plan basis" (kept record, #60 intent and revision, closed coverage, the head being replaced, the repair layer L) and reruns the seam check. If anything differs it discards the whole result and tries again, 3 attempts, then the head stays refused until the next hand-back, so a head is never built from two different states.
summary: A marker record and a run lock protect files written outside the gate from reclaim and the cleaners. The store's own Hub rows are deliberately left out of the recheck, or every plan would go stale while a window is open; they are read in one snapshot instead.
summary: F5: the collector reports local commit stalls of 120 s or more. The window saves them, and at hand-back or restart turns them into gaps, cut back to after the newest Hub row and dropped when the rows cannot be read.
changes: .plan/work/DESIGN-PUBLICATION-GATE/design.md, progress.md (no hub changes)
verification: none (read-only design; hub read with git show and git grep on main, task/COLLECT-GATE-cg and task/M03-T27b-t27b)
risks: On task/COLLECT-GATE-cg, ticks already commit while the hand-back holds the gate, and `import_seam_stored_rows` reads its four tables with no transaction, so a mixed read is possible today. PG-2 fixes it; land it with or soon after COLLECT-GATE.
risks: PG-4 depends on T27b and T27c reaching main. T27c must write any change to the active layer L under the gate.
risks: The cost of rerunning the seam check under the gate is unmeasured. PG-1 measures it; above 5 s, PG-4 uses a stored seam-state digest instead.
questions_for_g: none
### Findings
1. PG-1 phase timing and gate-held total in the log - Sonnet - not Tier A
2. PG-2 consistent reads without the gate (stored rows in one transaction, seam check without a write lock, plan basis read) - Sonnet - not Tier A
3. PG-3 marker record and hand-back run lock (reclaim and cleaners keep candidate files; a second hand-back reruns, none dropped) - Opus - Tier A
4. PG-4 vehicle hand-back split with recheck, retry and crash points (after T27b/c) - Opus - Tier A
5. PG-5 #60 resume, prepared month and legacy conversion off the gate - Opus - Tier A
6. GAP-1 collector reports local stalls to the window - Sonnet - not Tier A
7. GAP-2 hand-back and restart turn stalls into gaps cut back to Hub rows - Opus - not Tier A
Tasks 1-5 run in order; tasks 6-7 can run beside them.
