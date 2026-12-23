## RESULT M00-T14
status: done
summary: `CONTRIBUTING.md` now links `.plan/master-plan.md` as the plan, `.plan/STATE.md` as the status record and `.plan/archive/MASTER_PLAN.md` as the frozen definition. The old plan link (line 7) and the status procedure (line 13) are replaced. Every other rule is unchanged.
changes: CONTRIBUTING.md
verification: `! rg -n -F 'development/MASTER_PLAN.md' CONTRIBUTING.md && rg -q -F '.plan/STATE.md' CONTRIBUTING.md` passed. `git status --porcelain` is empty after the commit.
risks: The new status sentence says "through the plan's own procedure". The criteria give no wording for the procedure, so that phrase is my own.
questions_for_g: none
