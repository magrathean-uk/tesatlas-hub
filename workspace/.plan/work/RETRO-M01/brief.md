# Brief RETRO-M01 - retro for milestone M01

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: inplace (repository checkout; you append to one file).
- Ledger: `.plan/work/ledger.tsv`, columns in order: utc, task, role, launcher, model, effort, placement, exit, seconds, cost_usd, status, branch.
- Milestone file: `.plan/milestones/M01-*.md`; its "## Tasks" table lists the task ids.
- Results: `.plan/work/<task-id>/result.md` for each task of the milestone, its review `REV-<task-id>`, and any other task whose result names one of them.
- Target: `.plan/RETRO.md` (sections "## Keep" and "## Change" already exist).

## Task
1. Select the ledger rows for this milestone: ids starting `M01-` or `REV-M01-`, plus other ids whose result.md names a `M01` task.
2. With one short python3 or awk command, compute spend per launcher and per role: runs, total cost_usd, total seconds, non-zero exits.
3. From the ledger and results, list failures and retries: task, attempts, final status, cause (mechanical, technical or design), one line each.
4. Propose brief fixes: the brief file under `~/.claude/skills/plan/briefs/`, the problem seen, the one-line change. Only fixes backed by a failure or retry you listed.
5. Name what to keep: practices that worked, with the task ids that show it.
6. Append one section "## M01" at the end of `.plan/RETRO.md` with subsections Spend, Failures and retries, Proposed brief fixes, Keep. Use tables where they help.

## Constraints
- Edit only `.plan/RETRO.md`, append only, plus `/Users/owner/dev/source/teslatlas-service/.plan/work/RETRO-M01/` under the output contract; never rewrite existing sections. Do not edit briefs, the ledger or any result.md.
- Inputs are the ledger and result.md files only; never read raw.*, output.md or job-* directories.
- Report seconds as recorded; no unit conversions, no dates.
- Figures come from the ledger; when a row is missing or malformed, say so instead of guessing.
- Do not commit; the orchestrator checkpoints.

## Done when
- `.plan/RETRO.md` ends with the new "## M01" section and `git diff --numstat .plan/RETRO.md` shows additions only.
- The summary gives total runs, total cost and the failure count; changes lists `.plan/RETRO.md`.
- `### Findings` lists the proposed brief fixes, one line each, or "none".
- The RESULT block is at most 40 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT RETRO-M01

## RESULT RETRO-M01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/RETRO-M01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
