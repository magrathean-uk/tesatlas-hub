# Brief {{TASK_ID}} - apply the DEC-071 re-plan to the Hub plan files

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service`. The approved proposal is `.plan/work/REPLAN-DEC070/proposal.md`; the rulings are DEC-070 and DEC-071 at the end of `.plan/DECISIONS.md`. Follow the plan file contract in `~/.agents/skills/plan/SKILL.md` section 4 (milestone frontmatter, Definition-of-Done checkboxes each with a backticked command or "Review:", task table, "### <task-id>" blocks ending with `- verify:` and `- files:`).

## Task
Edit exactly these files to match DEC-071 and the proposal:
1. `.plan/milestones/M01-*.md`: Goal paragraph, DoD lines 4 and 5, task rows and blocks for M01-T06, M01-T07 (absorbs M01-T12), M01-T11 (closes after stage B continuation 2), M01-T12 (dropped, merged into T07), M01-T13 (finish V2 and retire, ordinary own-code work), and a new M01-T14 (W0: build-lock slots, Codex sandbox cargo proof, `scripts/verify-own-code.py` in `scripts/gate.sh`), each with owner, verify and files as in the proposal.
2. `.plan/milestones/M05-*.md`: the new 6-line Definition of Done (keep line 1 ticked), the weight 5, the task changes (T03 retitled to the own-code check, T04 parts 1 and 2, T05 and T07 kept, T06 dropped).
3. `.plan/milestones/M02-*.md` and `M04-*.md`: weight 15; M02-T03 starts after M01-T06 (config and CLI wiring stay in T10). `.plan/milestones/M06-*.md`: M06-T01 starts after M01-T06. `.plan/milestones/M08-*.md`: M08-T01 may start now as a draft.
4. `.plan/master-plan.md`: the milestone weights table and any clean-room process wording, replaced by DEC-070's rule 1. `.plan/ARCHITECTURE.md`: the same for process and conventions; keep the serialising files.
5. `.plan/STATE.md`: the re-baseline line "from 27% to 27% (26.6, DEC-071)", the blockers and next tasks as the proposal's wave 0 and 1; keep it within 40 lines.
6. `.plan/BACKLOG.md`: close TOOL-PC-04, the fence-runner rows and the `m-snapshot.py` offset row; keep the DEC-060 ACL-retry and G-DIAGNOSTIC-FLEET-WITNESS rows.
7. `/Users/owner/dev/source/teslatlas-service/AGENTS.md`: replace the clean-room and clean-side lines with DEC-070's rule 1, and the "one cargo build at a time by day" line with the two build slots of DEC-071 item 6. Change nothing else there.
Then run `python3 ~/.agents/skills/plan/scripts/percent.py --check` from the workspace root and fix the plan until it passes.

## Constraints
- Only those files. No code, no builds, no git commits (the coordinator commits). UK English, no em dashes. Quote no removed code.

## Done when
- `percent.py --check` passes; the summary lists each file changed and the new overall percentage.
