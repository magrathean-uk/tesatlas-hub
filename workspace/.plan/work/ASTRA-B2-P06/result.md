## RESULT ASTRA-B2-P06
status: done
summary: All five part-06 pull requests and all five issues were read against `0746980d` and main `bc911e27`, with collisions checked against the Fleet branch and the batch-2 list. Three land as they are (#75, #111, #113), #108 lands with a one-line change, #92 is held. Each issue has a disposition and each question for the owner has a draft. Every defect is still on main. No pull request overlaps the M08-T20 storage tasks.
changes: ../.plan/work/ASTRA-INTAKE/b2/part-06.md (149 lines, ends with the PROOFS block); progress at .plan/work/ASTRA-B2-P06/progress.md
verification: none (read-only review: no builds or tests; claims checked with git show, git diff and grep)
risks: #75 rejects a reply whose `id` differs from the stored REST id, so a stale stored id would make every Fleet read fail; check one live read per provider. #92 as pushed breaks `src/storage/db/tests/g2_4_m1.rs:303-316` (Sentry's comment is correct). Severities read lower than claimed for #75, #92, #111 and #113.
questions_for_g: none
### Findings
| PR | severity (claimed / read) | verdict | reason |
| --- | --- | --- | --- |
| #75 | critical / low | land | Real gap: the parser never checks the reply's `id`; the fix is one comparison, but triggering it needs a faulty provider or proxy. |
| #92 | critical / low | hold | Breaks `m1_t3_floor_fixture_rows_survive_to_head`; adds a schema table for a rare tie that the #101 fix should remove. If still needed, add `poll_observation_replays` to `g2_4_m1.rs:305-315`. |
| #108 | high / medium | land-with-change | Delete `OR ended_at_ms IS NOT NULL` from the new gap filter, so the backup's stop is also left out when the seal is deferred (`controller.rs:266-275`). |
| #111 | medium / low | land | One allowlist word makes a dead fallback live; no effect if real replies lack a root `timestamp`. |
| #113 | medium / low | land | The current route reads from one snapshot and opens one connection instead of three; the CLI path is a follow-up after Fleet lands. |
Issues: #54 backlog (low; under the lead's rule a reply in flight is not yet accepted). #101 fix before 1.0 (medium; settles #92). #102 fix before the Hub is installed on the owner's Mac (high; the import seam trusts coverage). #114 fix before 1.0, after the Fleet branch. #115 fix before 1.0.
Questions: all three are rules the lead can set. Drafts: a reply counts once saved to disk; coverage breaks at a silence over twice the mode's longest interval; last-seen refreshed at most every ten minutes.
Collisions: no textual conflicts. Fleet shares test files with #108 and #111, in hunks that do not overlap. #75 and #111 change separate hunks of `owner_api.rs`.
