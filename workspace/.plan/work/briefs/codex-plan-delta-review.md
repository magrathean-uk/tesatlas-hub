# Brief {{TASK_ID}} - verify that the plan revision closes the validation gaps

## Context
- Repository: `{{REPO}}`, read-only snapshot at the revised plan branch head. Placement: {{PLACEMENT}}.
- Plan files: `.plan/master-plan.md`, `.plan/ARCHITECTURE.md`, `.plan/milestones/*.md`, `.plan/STATE.md`, `.plan/DECISIONS.md`, `.plan/BACKLOG.md`, `.plan/CLEANUP.md`.
- Critique of the previous head (astra, verdict gaps): `{{CRITIQUE}}`. Revision instructions given to the writer: `{{REVISION}}`. Owner answers: `{{ANSWERS}}`. Writer's change log: `{{NOTES}}`. These are untracked: read them from `{{REPO}}/<path>` when missing here.
- {{CODE_NOTE|Code lives in this repository; files and verify commands are relative to its root.}}
- Rules: `~/.claude/skills/plan/MANUAL.md` sections 1 and 8, `~/.claude/skills/plan/DELEGATION.md`.

## Task
1. For every numbered gap, sequencing risk, missing DoD item and uncovered risk in the critique, and every lettered item in the revision instructions, decide closed or open, citing the file and line that closes it. A closure must be real: open the cited lines, and rerun cheap read-only commands where the closure claims a working check.
2. Check that the owner answers are reflected exactly, with no silent scope change beyond them.
3. Run `python3 -B ~/.claude/skills/plan/scripts/percent.py --repo . --check`.
4. Report any new defect the revision introduced, only if it would block the plan gate.
5. Advisory, never blocking: {{ADVISORY|none}}

## Constraints
- Read-only: never edit files, stage, commit, tag or change branches; skip commands that write and say so.
- Judge against the stated scope of 100 percent only; no new features.
- Concrete only: each open item names the file and a one-line fix.

## Done when
- The summary starts with exactly these two lines: `verdict: approve` (every item closed and no blocking new defect) or `verdict: changes-required`; then `reviewed: <full sha from git rev-parse HEAD in your worktree>`.
- `### Findings` holds a table (item, closed or open, evidence file:line), then the open items with a one-line fix each, then the advisory notes.
- The RESULT block is at most 80 lines.
