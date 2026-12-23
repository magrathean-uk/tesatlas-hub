## RESULT REV-M05-T03-12-O
status: done
summary: verdict: approve
reviewed: fadcafc and eacd55f1ba8de2f8d6aa8f9ded5c6b940c528090786e969a8dc184189a96edcf
Sheet rules 1 to 5, the three callers, R12-3 and the C2 caller contract are met, with C2 as the one definition. No DERIVED or VERBATIM item. All 9 `ind12_` tests pin their sheet item and would fail under the stub or the old rule. The `<=` survivor at projection.rs:1011 is truly equivalent. The non-equivalent survivor at direct.rs:2063 is accepted as a carried residual (T-1).
changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-T03-12-O/findings.md (new)
verification: I recomputed the snapshot tree hash with the snapshot tool's own rule and it matches the receipt (1694 files) - pass; the draft.diff sha256 matches the receipt - pass; the sheet sha256 matches c608d57e - pass; the coordinator's independence part-check (20261109T233203Z) shows open 0 and RESULT PASS - read, not rerun. No cargo and no builds.
risks: T-1: line direct.rs:2120 hands each sample to the new helper, and no test outside the ignored PostgreSQL corpus test (direct/tests.rs:1022) covers it. That test would not catch the line being dropped (charge rows would come out with null kind, type and peak). Recommendation: assert kind and peak there and run it where a test PostgreSQL exists. | T-2: the C2 T90 test checks the projection output, not what the API serves, as the writer brief placed it. | E-1: the audit's dispositioned total fell from 1,093 to 1,033 between the last two independence runs (open 0 in both); the coordinator may record why.
questions_for_g: none
### Findings
- Spec: all clauses met. Non-blocking: O-1, at direct.rs:2031 the clippy too-many-arguments allowance now sits on the new 2-argument helper, not write_charges (no effect, because of the crate-level allowance at lib.rs:6). O-2, the dead-code reason at C2AGG:102 still names the closed-import caller, which never calls that method. O-3, the wording of items 2 and 4 at C2AGG:22-29 is out of date. None needs a fix round.
- Tests: the 9 equivalence tests are unchanged apart from fixture visibility and pass 9/9. The 9 `ind12_` tests pass 9/9. Mutant run 1: 11 of 15 caught, 2 survived (both judged above), 2 unviable.
- Comparison: INDEPENDENT for the type rule (C2), kind (C3), peak (C4), process columns (C7), C2 text (C13) and tests (C14). SAME-FACTS for the state layout (C1), interval (C5), from_samples (C6), output wiring (C8), project_vehicle (C9), efficiency comment (C10), direct helper (C11) and fragments visibility (C12). The type rule follows neither the removed rule (last typed sample with positive power) nor the upstream rule (most frequent type among powered samples, U1 log.ex:450-456, U2 :492-498). The efficiency comment cites no product, interface or log.
- Independence: tree hash and diff hash verified; open hits 0; the writer's notes list the environment reads and no renamed names.
- Gaps for a fix round: none.
