## RESULT APPLY-DEC071
status: done
summary: DEC-071 is applied to all 14 named files. `percent.py --check` passes (exit 0) with overall 27% (26.6), M01 33% and M05 17% (1 of 6 DoD lines ticked). M05-T03 was `active`; I set it to `todo` because its scope is now the own-code check. The M01-T11 and M01-T13 verify commands, the M01-T14 verify script `scripts/dev/test-with-heavy-build-lock.sh`, and the `verify-own-code.py` verify entries are proposed wording; W0 creates the scripts.
changes: `.plan/milestones/M01-goal2-parts.md`, `M02-token-guard.md`, `M04-collection.md`, `M05-independence.md`, `M06-backups.md`, `M08-beta-acceptance.md`, `.plan/master-plan.md`, `.plan/ARCHITECTURE.md`, `.plan/STATE.md` (38 lines), `.plan/BACKLOG.md`, `/Users/owner/dev/source/teslatlas-service/AGENTS.md`
verification: `python3 ~/.agents/skills/plan/scripts/percent.py --check` pass; `STATE.md` is 38 lines; `rg` finds no clean-room wording left in `AGENTS.md`, `master-plan.md` or `ARCHITECTURE.md`
risks:
- M01-T12 and M05-T06 are marked `dropped` in their task rows. `percent.py` accepted that status, but check how the plan skill's dispatcher treats it.
- M01-T11 is set to `active` because batch-116 is still running; the coordinator should mark it done when the batch finishes.
- Not checked: the milestone DoD still counts M01-T14 as a task, and its verify commands have not been run.
questions_for_g: none
