## RESULT REV-CX-PG1
status: done
summary: Reviewed frozen Hub commit `9b1c0f0a`. Three P2 findings. No P1 findings.
changes: .plan/work/REV-CX-PG1/findings.md, .plan/work/REV-CX-PG1/progress.md
verification: Static review with `git show`, `git diff` and `git grep` completed. `git diff --check 3fe86550...9b1c0f0a` passed. No build or tests run.
risks: none
questions_for_g: none

### Findings

**Verdict: changes required**

- **P2** `hub/src/runtime/operator/authority.rs:881`. The total is sampled before the final log write releases control. The gate stays locked during that write, so a two-second log stall adds two seconds of gate contention missing from the total.
- **P2** `hub/src/import/source_db/importer/physical_kept.rs:610`. A committed import can finish schema 2.2 publication and then fail during the seam operation. The error exits before the `resume` event, leaving the work unaccounted for in the phase logs.
- **P2** `hub/src/import/source_db/importer/physical_kept.rs:585`. Settling an interrupted repair walks the kept vehicles again. Both walks emit `checks` for the same vehicle under one gate-held total, with no way to distinguish the passes.
