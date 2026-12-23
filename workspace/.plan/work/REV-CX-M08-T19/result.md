## RESULT REV-CX-M08-T19
status: done
summary: verdict: changes-required
  reviewed: 1597da78
  Completed the review: two blocking corruption sequences, five should-fix items and three notes.
changes: .plan/work/REV-CX-M08-T19/findings.md; .plan/work/REV-CX-M08-T19/progress.md
verification: git diff, git show and git grep inspection completed; no builds or tests, as instructed.
risks: Corruption counterexamples are static findings, not executed fault injections; lab measurements were not reproduced.
questions_for_g: none
### Findings

- Blocking B1, src/import/source_db/stage/sealed_copy.rs:120: an unchecked working-copy index can silently omit charge samples from valid published packs.
- Blocking B2, src/sync/hub_pack/physical_row_scan.rs:83: transient pack substitution during comparison can omit a needed delta update despite later successful hashes.
- Full findings and all six requested traces: .plan/work/REV-CX-M08-T19/findings.md.
