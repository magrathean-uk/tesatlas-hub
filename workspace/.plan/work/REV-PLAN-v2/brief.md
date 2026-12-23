# Brief REV-PLAN-v2 - verify that the plan revision closes the validation gaps

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`, read-only snapshot at the revised plan branch head. Placement: readonly.
- Plan files: `.plan/master-plan.md`, `.plan/ARCHITECTURE.md`, `.plan/milestones/*.md`, `.plan/STATE.md`, `.plan/DECISIONS.md`, `.plan/BACKLOG.md`, `.plan/CLEANUP.md`.
- Critique of the previous head (astra, verdict gaps): `/Users/owner/dev/source/teslatlas-service/.plan/work/VAL-v2/result.md`. Revision instructions given to the writer: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/revision-1.md`. Owner answers: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/answers.md`. Writer's change log: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/notes.md`. These are untracked: read them from `/Users/owner/dev/source/teslatlas-service/<path>` when missing here.
- Code lives outside this repository: every acceptance block names - repo:; hub is /Users/owner/dev/source/teslatlas-service/hub, teslatlas-home-assistant is /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant and workspace is this worktree; files and verify commands are relative to that repository's root: check them there, read-only.
- Rules: `~/.claude/skills/plan/MANUAL.md` sections 1 and 8, `~/.claude/skills/plan/DELEGATION.md`.

## Task
1. For every numbered gap, sequencing risk, missing DoD item and uncovered risk in the critique, and every lettered item in the revision instructions, decide closed or open, citing the file and line that closes it. A closure must be real: open the cited lines, and rerun cheap read-only commands where the closure claims a working check.
2. Check that the owner answers are reflected exactly, with no silent scope change beyond them.
3. Run `python3 -B ~/.claude/skills/plan/scripts/percent.py --repo . --check`.
4. Report any new defect the revision introduced, only if it would block the plan gate.
5. Advisory, never blocking: say whether real-Hub, drive and diagnostic evidence is kept on the internal drive (never in .plan/work or 4TB worktrees) with only redacted references in the plan.

## Constraints
- Read-only: never edit files, stage, commit, tag or change branches; skip commands that write and say so.
- Judge against the stated scope of 100 percent only; no new features.
- Concrete only: each open item names the file and a one-line fix.

## Done when
- The summary starts with exactly these two lines: `verdict: approve` (every item closed and no blocking new defect) or `verdict: changes-required`; then `reviewed: <full sha from git rev-parse HEAD in your worktree>`.
- `### Findings` holds a table (item, closed or open, evidence file:line), then the open items with a one-line fix each, then the advisory notes.
- The RESULT block is at most 80 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-PLAN-v2

## RESULT REV-PLAN-v2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-PLAN-v2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
