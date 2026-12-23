## RESULT ISSUES-B2-TRIAGE
status: done
summary: I triaged all 45 open finding issues against hub main 2012bb8b (tracker #9 left alone). Results: 31 FIX, 2 DUP (#77 and #99, both of #60), 12 DECLINE and 0 fully FIXED. No commit on main names any of these issues. Commit 18804e7b fixes only the default-provider part of #15. 23 of the FIX items fall into 6 one-writer batches. The other 8 are too large for one writer and need design work: 6 storage items, the #38 shutdown deadline and the #32 phone contract change. Where an earlier Astra intake had already read an issue, I confirmed its cited code is unchanged on 2012bb8b.
changes: .plan/work/ISSUES-B2-TRIAGE/triage.md (table, batches, design list), progress.md, issues.json, prs.json, compact.txt
verification: read-only checks only: gh issue/pr list, git log/show/grep on origin/main 2012bb8b. Nothing was built or tested.
risks: For the B2-era issues I checked that each cited function or line is still there; I did not re-trace every path on 2012bb8b. Batches B3 (owner_supervision.rs) and B2 (scheduler files) sit next to each other, so a writer straying out of its files could cause a merge conflict. #15 can only be closed by changing docs/legal/privacy.md, which is owner-controlled.
questions_for_g: #15: may the notice at docs/legal/privacy.md:33 be corrected from zoom 19 to the zoom 18 the code actually sends? I recommend yes: leave the code at 18 and fix the notice. Should the M08-T20 storage design items, which are not yet in master-plan, be scheduled? They are needed for #60, #98, #100, #106, #109 and #51 (and so #77 and #99).
### Findings
- B1 docs: #29 (configuration.md:81 browser route list), #50 (configuration.md:469 recovery cell), #63 (import guide wording), #15 (privacy.md:33, owner edit)
- B2 collector scheduler and readiness: #48, #49, #81 (scheduler_state.rs, scheduler_errors.rs, account-row migration, readiness.rs)
- B3 collector live loop: #85, #86, #114, #115 (streaming.rs, owner/fleet_supervision.rs, collector_state.rs, tick.rs)
- B4 observations, coverage, lifecycle, exit code: #13, #26, #101, #102 (drive_and_charge.rs, projection.rs and observation_persistence.rs, collection_coverage.rs, dispatch.rs). Fixing #101 also settles open PR #92.
- B5 import source reader: #59, #64, #67, #68, #69 (migration.rs, connection.rs, decoding.rs, direct.rs, control.rs)
- B6 import publication: #52, #53, #76 (compression.rs, import_seam_publication.rs, transaction_helpers.rs and its promote callers)
- Design-scale FIX, not batched: #60 (plus dups #77, #99), #98, #109, #100, #51, #106, #38, #32
- DECLINE: #11 (owner ruling), #16, #35, #37, #54, #61, #65, #66, #70, #71, #72, #73. Each has a one-line reason in triage.md.
