## RESULT ASTRA-B2-P04
status: done
summary: Second reading of part 04 written: 5 pull requests (#55, #74, #83, #96 land; #90 hold), 4 issues and 3 owner questions dispositioned, PROOFS block for the four that land. No collector source changed on main since 0746980d, so every defect is still present at bc911e27. The Fleet branch (1116e505) touches no scheduler file; its edits to tests/error_policy.rs (lines 1470-1641) sit above #96's append. #96 and #107 (part 05) both rewrite drive_requests in src/collection/collector/tick.rs.
changes: ../.plan/work/ASTRA-INTAKE/b2/part-04.md (168 lines); .plan/work/ASTRA-B2-P04/progress.md
verification: none (read-only review; no builds or tests run)
risks: #90's request cost claim is wrong for the Owner wire (4x requests during an offline install); #96 needs a hand-merge with #107 in tick.rs drive_requests; #48 severity proposed down from high to medium
questions_for_g: none (all three part 04 questions already answered in replies-given.md; drafts match)
### Findings
| PR | Severity | Verdict | Reason |
|---|---|---|---|
| #55 | medium | land | The first vehicle list after a restart re-applies a stored pause the owner had already resumed; the fix skips that second, redundant apply. |
| #74 | medium | land | Repeated Park frames bypass a failed read's back-off; the fix leaves the retry time in place. |
| #83 | medium | land | A car whose update went stale stays Offline while lists say online; clearing the reported state lets the existing wake path run. |
| #90 | medium | hold | The base keeps reading an offline update on purpose (src/collection/collector/scheduler_errors.rs:971-975); the fix sends 4x the Owner requests. Lead to choose the rule; recommend decline plus a correction to docs/guides/configuration.md:285-286. |
| #96 | medium | land | Queued Owner requests still send after a 429; the fix stops the tick as for a sign-out. Land before #107, which has to re-apply the change in the same loop. |
Issues: #48 real, medium not high, fix before 1.0; #49 real, low, backlog; #50 real, low, fix before the Hub is installed on the owner's Mac (one cell in the operator guide's table); #81 real, medium, fix before 1.0, and add P04-F09 to its scope.
Questions: drive start during suspension = owner's product decision (keep the sleep interval and document the delay); Retry-After scope = lead rule (per provider origin, all request kinds); collector retry = lead rule (accepted, waits, never shortens a Retry-After).
