## RESULT DESIGN-STORAGE-SIZE
status: done
summary: Written the 96-line design covering all five questions and three implementation tasks.
changes: .plan/work/DESIGN-STORAGE-SIZE/design.md; .plan/work/DESIGN-STORAGE-SIZE/progress.md
verification: PASS: document checks, size arithmetic, frozen-main and 12 path checks using git show; no builds or product tests.
risks: Compression estimate needs fixture measurement; temporary working space exceeds retained size.
questions_for_g: none
### Findings

- Exact changed hand-backs currently need the full historical payload. Recommend one lossless compressed replay base.
- Projected retained size: 3.07-3.37 GB before catalogue savings, subject to measurement.
- M08-T29 reclaims the second stage if its UUID is absent from `vehicles`; stale vehicle rows can protect it.
- Takeover retirement requires a pack-backed publication path before deleting the live stage.
- Current main already implements catalogue compaction; WAL and expired packs need separate accounting.
