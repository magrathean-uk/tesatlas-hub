## RESULT REV-M05-T03-12-X
status: partial
summary: verdict: approve
reviewed: fadcafc and eacd55f1ba8de2f8d6aa8f9ded5c6b940c528090786e969a8dc184189a96edcf
Comparison lens completed with no DERIVED or VERBATIM findings. The read-only sandbox prevents creating findings.md; findings are supplied below for coordinator preservation.
changes: none
verification: git show, targeted source comparison and in-memory upstream similarity scan PASS; clean-development doctor FAIL, lifecycle-lock owner unverifiable
risks: findings.md remains unwritten; spec, tests and independence-evidence lenses require the separate Opus verdict
questions_for_g: none
### Findings

Scope: area 12 comparison lens only. Approval applies to this lens and does not replace the Opus acceptance requirements.

Path aliases: N = R/snapshot/hub; H = old Hub at fadcafc284c2fb2b13a3ca54c97c770fe841bdb0; P = src/import/source_db/projection.rs; C = src/runtime/lifecycle/imported_charge_aggregates.rs; T = src/import/source_db/projection/charger_type_tests.rs. Upstream citations are relative to the rendered U1 and U2 roots.

| New path:line | Nearest old-side unit | Nearest upstream unit, U1 / U2 | Class and reasoning |
|---|---|---|---|
| N/P:995,1004 | H/P:990,1004 | lib/teslamate/log.ex:447 / :489 | INDEPENDENT: fixed-size state delegates evidence and power to C2 and keys the informative type; upstream uses database aggregate queries. |
| N/P:1009 | H/P:1011 | lib/teslamate/vehicles/vehicle.ex:1718 / :1818, nearest sample-field transport | INDEPENDENT: C2 evidence replaces present-flag aggregation; shared vehicle field names are interface facts. |
| N/P:1011 | H/P:1020 | lib/teslamate/log.ex:454 / :496 | INDEPENDENT: earliest informative keyed type replaces both old last-observed positive-power selection and upstream positive-power modal selection. |
| N/P:1015 | H/P:1014 | lib/teslamate/log.ex:459 / :501, nearest session aggregation | INDEPENDENT: calls C2’s finite, non-negative peak step rather than duplicating the old maximum or upstream SQL sequence. |
| N/P:1021 | H/P:1005 | lib/teslamate/log.ex:464 / :506, nearest sample endpoints | SAME-FACTS: extrema of the mandated timestamp/id key implement the sheet’s interval requirement using ordinary minimum/maximum operations. |
| N/P:1025 | H/P:1036 | lib/teslamate/log.ex:447 / :489, no direct iterator counterpart | SAME-FACTS: retained public constructor and default/observe iteration are the specified accumulator interface and generic fold mechanics. |
| N/P:1244 | H/P:1262 | lib/teslamate/log.ex:466 / :508 | SAME-FACTS: stored process columns are copied including nulls; sample-derived fallbacks and their state are removed. |
| N/P:1250 | H/P:1276 | lib/teslamate/log.ex:464 / :506 | SAME-FACTS: required Hub interval widening remains; upstream derives endpoints rather than widening stored process bounds. |
| N/P:1266,1278,1280 | H/P:1296,1308,1310 | lib/teslamate/log.ex:481 / :523 | SAME-FACTS: published field identities remain; values now come from the mandated C2-backed accumulator. |
| N/P:1461 | H/P:1491 | lib/teslamate/log.ex:459 / :501, nearest session grouping | INDEPENDENT: removes the sample sort and uses the keyed fold; retained relation lookup and grouping are existing Hub caller scaffolding. |
| N/src/import/source_db/fragments.rs:771,794 | H/same:771,794 | lib/teslamate/log.ex:447 / :489, no staged-page counterpart | INDEPENDENT: visibility-only change preserves Hub paging and mismatch refusal; the shared accumulator replaces the old rule. |
| N/src/import/source_db/direct.rs:2033,2119 | H/same:2109 | lib/teslamate/log.ex:447 / :489, no binary-copy counterpart | INDEPENDENT: extracts the existing per-process observation step; retention checks and COPY orchestration remain Hub scaffolding. |
| N/P:1546 | H/P:1577 | lib/teslamate/log.ex:672 / :714 | SAME-FACTS: comment describes column and Hub units plus the conversion heuristic; it cites no other product, interface or log. |
| N/C:7,16,63,164 | H/C:7,18,65,165 | lib/teslamate/log.ex:447 / :489, no shared-C2 counterpart | INDEPENDENT: comments document the newly wired keyed caller and ordered oracle; accepted C2 implementation remains unchanged. |
| N/T:6,19,30,34 | H/src/import/source_db/projection/tests.rs:14 | test/teslamate/log/log_charging_test.exs:1 / :1, nearest fixture machinery | INDEPENDENT: small Hub fixtures adapt existing Hub history and projection helpers. |
| N/T:39,58,72,173,199,236 | H/P:1004,1262,1568 | lib/teslamate/log.ex:447,643 / :489,685 | INDEPENDENT: cases distinguish the sheet’s rules from the removed rule and upstream aggregation; constants describe contract cases. |
| N/T:84,97 | H/C:69,169 | lib/teslamate/log.ex:459 / :501, no permutation-oracle counterpart | INDEPENDENT: generated sample permutations compare the keyed state with ordered C2 results. |
| N/T:133,221 | H/P:1476; H/fragments.rs:771; H/direct.rs:2032 | lib/teslamate/log.ex:447 / :489, no Hub caller-equivalence counterpart | INDEPENDENT: reversed-id caller comparison and closed-import C2 oracle follow the Hub sheet. |
| N/src/import/source_db/projection/tests.rs:14; N/P:1738 | H/same tests:14; H/P test-module registration | no corresponding upstream unit | SAME-FACTS: test-helper visibility and Rust module registration are mechanical access requirements. |

Gaps: none in the comparison lens. R12-1 is removed, R12-2 fallbacks are removed, and R12-3 is reworded as required.

DEC-063’s non-equivalent direct-orchestration survivor belongs to the Opus tests lens. This approval makes no equivalence claim about it.

Method: read the plan criteria, relevant decisions, sheet, previous row-12 findings, audit row, writer report and notes, receipt, changed-file inventory and draft diff. Compared the six changed files with the named old Hub extents and both upstream implementations, following selection predicates, ordering, state, fallbacks, caller wiring and comments.

Supplementary scan: tokenised added diff lines into 1,721 identifier/number tokens and compared twelve-token windows against upstream lib/ and test/ Elixir sources. U1: 161 files, zero matching windows. U2: 173 files, zero matching windows. This supplements structural review and is not proof of provenance.

No builds, cargo, network, Git writes, upstream copies or other-area mirror reads were performed. Storage diagnostic failure was reported and left untouched.
