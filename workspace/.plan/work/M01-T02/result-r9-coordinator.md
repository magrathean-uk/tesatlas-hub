<!-- Coordinator copy of the round 9 RESULT, recovered verbatim from the orchestrator session. -->
## RESULT M01-T02
status: partial
summary: Approach 3 stopped on a Fleet restart that reuses a revoked admission. V1 ledger: 189/190. [Report](/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json).
changes: 23 files this round; cumulative 77 changed, 9 added; remaining V1 markers: 0.
verification: V1 43 passed; C5 4 passed; focused ten passed five times; Legacy 163 passed twice; Collector 710 passed twice, 1 ignored each; E/K/S/M 74 passed; Fleet API 29 passed; State 122 passed; Stream 164 passed. Fleet: 18 passed, 1 FAILED: auth::fleet_credentials::tests::nb_detached_exchange_refuses_persistence_after_admission_loss. Storage: 538 passed, 3 permitted V2 failures, 1 ignored. Check and listing passed; positive per-file warning deltas: 0.
risks: GAP-FIXTURE-RESTART-REVOKED-ADMISSION; GAP-INHERITED-METADATA; GAP-R8-RESULT-MISSING. Coordinator audit and review pending.
questions_for_g: none
