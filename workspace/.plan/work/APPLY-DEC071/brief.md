# Brief APPLY-DEC071 - apply the DEC-071 re-plan to the Hub plan files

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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT APPLY-DEC071

## RESULT APPLY-DEC071
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/APPLY-DEC071/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
