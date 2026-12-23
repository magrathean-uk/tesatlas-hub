claude: subtype success, is_error false, turns 9

I made the three revision-2 fixes and committed them on `task/PLAN-v2-plan-v2`. I skipped the step-0 reset because the reset commit `20946b6` is already on the branch, and revision-2 says not to run it again. The percent check passes and the plan stands at 7%.

## RESULT PLAN-v2
status: done
summary: Revision round 2 made only the three fixes the critique asked for; DEC-001 was edited in place.
N1: STATE.md now says "from 0% to 7% (DEC-001)", and DEC-001 explains the weighting (draft 1 showed 9% on 69 items).
N2: M08 has a new checklist item and M08-T05 now runs the workspace `scripts/gate.sh syntax` and `governance` checks.
Private evidence: raw real-Hub, drive, token-window and diagnostic evidence goes only to `~/dev/machine/records/teslatlas/hub-evidence/<task-id>/` (internal drive, mode 0700). `.plan/work` keeps only redacted attestations, hashes and paths. This changes 8 tasks.
No step-0 reset: `20946b6` was already on the branch and revision-2 forbids a second one. current: 7%
changes: .plan/STATE.md, .plan/DECISIONS.md, .plan/ARCHITECTURE.md, .plan/milestones/M02-token-guard.md, M03-import.md, M04-collection.md, M06-backups.md, M07-clients.md, M08-beta-acceptance.md; notes.md appended; commit 09b6d58
verification: percent.py --repo . --check pass (overall 7%); master-plan.md 71 lines, STATE.md 28 lines
risks: The evidence checks look only at the directory and its mode; nothing automatically proves an attestation is redacted, so the reviewer has to check it. clean-development lifecycle registration failed at session start and doctor reported failures (review-1.md:57); I made no repairs and G should run `clean-development doctor`. The App M05 file is still missing, so the cross-plan link is unverified.
questions_for_g: none
### Findings
| id | name | weight | DoD items | ticked |
|---|---|---|---|---|
| M00 | foundation | 10 | 17 | 2 |
| M01 | goal2-parts | 17 | 9 | 1 |
| M02 | token-guard | 13 | 11 | 0 |
| M03 | import | 11 | 8 | 1 |
| M04 | collection | 13 | 9 | 0 |
| M05 | independence | 9 | 7 | 1 |
| M06 | backups | 10 | 8 | 0 |
| M07 | clients | 8 | 9 | 1 |
| M08 | beta-acceptance | 9 | 13 | 1 |
current: 7% (91 DoD items, 7 ticked with evidence; percent.py; the per-milestone counts other than M08 were not recounted this round)
Change log: /Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/notes.md (revision round 2 section)
