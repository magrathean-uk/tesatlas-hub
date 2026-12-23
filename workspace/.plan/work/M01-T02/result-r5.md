## RESULT M01-T02
status: partial
summary: Acceptance incomplete: CT21 gap, 13 missing selectors and 123 failing ledger entries.
changes: 45 modified and 6 added Hub files; report and notes written.
verification: cargo check PASS, 0 errors, 767 warnings; test counts below are passed/failed/ignored.
risks: 299 V1 markers remain; 40 warnings above per-file base counts; fence audit, full suite and independent review pending.
questions_for_g: none

### Findings
V1 29/1/0, selected 30 of 43; FAILED ct021_rotation_disk_full.
C5 4/0/0; FAILED none.
Fleet API 29/0/0; FAILED none.
E, K, S and M combined 68/0/0; FAILED none.
V1 ledger 67/123/0, all 190 selected; FAILED names in report.
Collector 627/83/1; 57 of the baseline’s 140 failures now pass.
New failure candidates in completed selections: 0.

Gaps: 8 total, 7 open.
GAP-CT21-FULL
GAP-C5-GENERATION-ASSERTIONS
GAP-V1-SELECTORS
GAP-V1-PROOF-COVERAGE
GAP-V1-LEDGER
GAP-V1-MARKERS
GAP-WARNINGS
GAP-CT22-THRESHOLD-TEXT - resolved by frozen specification priority.

[report.json](/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json)
