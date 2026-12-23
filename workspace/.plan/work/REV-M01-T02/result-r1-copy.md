## RESULT REV-M01-T02
status: done
summary: verdict: changes-required
  reviewed: cf3aae2eb07f7c9613d9f7db18806aba802f240955ca3651ad8eb8070a1e7d5a
  The tree hash matches the manifest and disk (1,273 files). Scope, the V1 lens, CT21 under DEC-036, the 3 storage tests being V2's and the fence (0 open, 36 sampled dispositions consistent, 79 identity-only scan hits) are all met.
  6 gaps: 3 blocking (missing M recovery run and no coordinator test run, wider intermittent failures, one unlogged C5 assertion), 1 medium, 2 low.
  Detail: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings.md
changes: .plan/work/REV-M01-T02/findings.md, part-check-audit-V1.txt, disposition-sample.txt (all new)
verification: tree hash recompute pass; PART_CHECK_AUDIT_ONLY=1 part-check.sh V1 CLEAN, 0 open, 5,779 dispositioned (logs part-check-logs/V1-20261109T103207Z-22257); no cargo or tests run (read-only brief)
risks: three C5 outcome failures in the full Legacy run are not root-caused, so a product race is not excluded; every test count rests on the writer's logs; "one vault per process" holds only because callers build one manager
questions_for_g: none

### Findings
1. M row `g24_m2_recovery::` (4 tests) never ran on m2v1g; it appears only in listing logs, although V1 edited `g24_m2_recovery.rs`. No coordinator out-of-sandbox test run exists for round 7. Fix: the coordinator runs every focused and ledger selection on the frozen tree (DEC-026, checklist M row).
2. The full Legacy run (`test-ledger-233.log`) failed 4 tests with 3 different signatures: `tests.rs:152` StoredPairInvalid, `:247` and `:312` refresh_now outcomes, and the fixture open at `fixtures.rs:113`. The full Collector run (`test-ledger-247.log`) failed 5 more. All 9 passed only in focused reruns. Cause of the fixture-open failure:
   - the vault registry in `fixtures.rs:28` is process-global, and its lookup and open (`:110-114`) are not atomic;
   - the fixture opens a second store with a fixed clock, so one test can hold two live vaults.
   Judgement: a test-isolation flaw, not a proven product defect. Fix: isolate the fixtures, then get clean repeated full runs (sheet 6.11, R55).
3. `credentials/tests.rs:504`: the C5 expected value changed from an independent OLD-G to `managed.generation()`, which the test compares with itself, so it cannot fail. It is missing from `c5_adaptations` (DEC-028 item 1, sheet 6.12). Fix: log it and compare against an independent value.
4. Medium: the Legacy and Fleet constructors open their own vault from a HubStore (`fleet_credentials.rs:469-520`, `credentials.rs:585-627`) instead of taking one (sheet 1.4, R55). The connection-taken flag is never released (`credential_pairs.rs:395-399`), so a second construction in one process fails. Fix: pass the vault in, or a coordinator ruling that this is transitional.
5. Low: the logged file:line values for outside-section-4 edits are stale (round 4) or whole-file. The R61 refresh-owner demotion (`credentials.rs:678`) is logged only under a generic requirement. Fix: regenerate the lines against the snapshot (DEC-026, DEC-027).
6. Low: the CT103 cut-point probe (`credential_pairs.rs:~1933`) is a copy of the accepted probe (`:1816`), not the probe with a callback added (sheet 3.5 item 3). Fix: share one body.
- Met: lock discipline, persist-before-use, barriers, rotation during refresh, WireSecret and empty secrets, S delta under DEC-020, 026 and 027, the X8 changes to C5 tests t30, t32, t77 and t87, and section 6 items 1-10, 13 and 14.
- Writer-log counts: V1 43/0; C5 4/0; Fleet API 29/0; E 10, K 9, S 29 plus suffix 2, M 20; ledger 190 V1 entries passed (with reruns). Storage's 3 failures are V2 ledger entries in a file V1 did not touch.
