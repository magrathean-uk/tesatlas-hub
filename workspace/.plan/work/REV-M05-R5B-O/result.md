## RESULT REV-M05-R5B-O
status: done
summary: verdict: rewrite-needed - row 5 (C3 only: one leftover pre-rewrite comment and one fixture literal; no policy or state-machine rewrite)
  verdict: rewrite-needed - C3; verdict: independent - C4; verdict: independent - C5
  reviewed: eefa1b18eb1340dc521bb8abf40b6d05574983b2
  O1 to O4 closed: the comparison is done, O2 is an accepted survivor rather than equivalent, the O3 hash recomputes exactly, and the O4 survivors were later killed.
changes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R5B-O/findings.md (new)
verification: state-hash recompute over git archive f576e79 with a temporary index: pass, bf076937964e590e9d288f7b55d1aa88603f563a277bb95d837155f9197ef528 exact. Blame-age map, literal cross-match and test-title similarity scripts (python3 -I -B): ran, results in findings section 6. The broad lab search for bf076937 was stopped at its time limit; a targeted search found it and nothing depends on the broad one. No cargo, builds, network or git writes.
risks: <note on a fixture identity, since replaced>
  The C3-T1 match cannot establish who copied whom. The version part has been in the hub since 2026-08-17; only the suffix coincides with v4.3.0, and the hub added it after v4.3.0's release commit.
  Mutant kills are taken from the lab records (P6) and were not re-run.
questions_for_g: none
### Findings
- C3-12 DERIVED (comment), `src/collection/collector/streaming.rs:190-191` vs U42 `lib/teslamate/api.ex:101-105,270-283`. This pre-rewrite line (43d7e96) still states upstream's fuse threshold ("sixth 401"). The hub's own fuse stops at the third counted rejection (`legacy_auth/state.rs:52-56`). Rewrite the comment from the hub's own rule.
- C3-T1 VERBATIM (literal), `src/collection/collector/tests/provider_secret_scrub.rs:448` vs U43 `test/support/characterization.ex:35`, `test/teslamate/characterization_test.exs:562`. The synthetic car-version string is identical. Pick a new value at :448; :460 and :473 use the constant.
- C3 otherwise independent or same-facts:
  - The cadence table differs; the two equal values each carry the hub's own reason.
  - Sleep evidence, back-off, holds and the supervision loop are independent.
  - The phase names, the imported suspend settings and the Owner API status codes are facts the hub has to follow.
  - Test names: none pairs with an upstream test title at similarity 0.5 or above.
- C4 independent:
  - The hosts, message types and column names are protocol facts.
  - The column order, parser, failure classes, back-off, liveness and echo guard are all the hub's own.
- C5 independent:
  - The OAuth fields and RFC 6749 error codes are facts.
  - The issuer pinning, schedule, retry, rejection fuse, answer table and persistence are the hub's own.
  - The refresh at three quarters of the lifetime and the 300 s retry cap equal upstream values in number only.
- O2: at `streaming.rs:1099-1120` and `:1452`, the clock is read twice. Under the mutant the silence deadline moves earlier by that small gap, so it is not equivalent. The amended ruling "accepted survivor (timing-only)" holds, and the code is unchanged since f576e79. One record is stale: `survivors-20261019/report.json` `mutants_after_v2` still counts it as EQUIVALENT.
- O3: bf076937 is the content of tree 67993019 applied over d71d98b (119 changed and 83 new files = 202). The match depends on git's default 7-character abbreviation.
- O4: `p6-results-merged-20261019.json` records M24, M25 and M27 as killed. The killing tests are at `collector/tests/loop_drain.rs:549,579,675,1307`, and the wiring at `owner_supervision.rs:310,434,818` is intact. The carried limits from section 11 still match the code.
- Codex reconciliation:
  - I confirm all its items, including C3-T1, O2, O3 and O4.
  - It missed C3-12, the stale EQUIVALENT count in the report and the fixture identity risk.
- Method:
  - Units mapped per findings section 1, then reading of state machines, tables, timers, parsers and fixtures.
  - Blame-age map against f576e79^ to find code that predates the rewrite.
  - Literal cross-match against e8d24886 and the v4.3.0 characterization fixtures.
  - Test-title similarity and a search of comments for parity claims.
