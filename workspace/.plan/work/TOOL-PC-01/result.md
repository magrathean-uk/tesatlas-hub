## RESULT TOOL-PC-01
status: partial
summary: Candidate ready. Atomic swap and installed selftest blocked because the required pgrep check cannot access the process list. Installed runner unchanged.
changes: M2/part-check.sh.next; runner fixtures/logs; .plan/work/TOOL-PC-01/ report and evidence.
verification: Syntax PASS; candidate selftest 187/187 PASS, including the old 158; all requested before/candidate audits completed with identical input hashes.
risks: New hits remain unclassified; ind-12 lacks writer logs; superseded diagnostic M audit remains active in session 82040.
questions_for_g: none
### Findings

After counts are prospective, from the candidate.

| Part | Open before | Candidate after | New records |
|---|---:|---:|---:|
| E | 0 | 0 | 0 |
| K | 0 | 1 | 1 |
| S | 0 | 0 | 0 |
| M | 0 | 50 | 13 |
| V1 | 0 | 0 | 0 |
| V2 | 0 | 110 | 9 |
| independence | unavailable | unavailable | 0 |

Record 34 flags. Every new record and covered path is listed in [report.md](/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/report.md).
