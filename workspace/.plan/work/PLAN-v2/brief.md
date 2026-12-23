# Brief PLAN-v2 - write the product plan (mode reset)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: branch. Branch: task/PLAN-v2-plan-v2 (the plan branch; your worktree is the working directory).
- Product description: /Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/product.md. G's answers: /Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/answers.md. Assessment of the existing code: /Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md. Any of these may be none.
- Critique to address: /Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/revision-2.md
- Structure to follow exactly: the current `.plan/` files (master-plan.md, ARCHITECTURE.md, milestones/M00-foundation.md, BACKLOG.md, DECISIONS.md, STATE.md); pristine copies in `~/.claude/skills/plan/templates/plan/`.
- Rules: `~/.claude/skills/plan/MANUAL.md` section 1 (ids, percentage) and `~/.claude/skills/plan/DELEGATION.md` (roles, sizes, tags).
- A relative input path missing from your worktree is read from `/Users/owner/dev/source/teslatlas-service/<path>`.

## Task
0. Mode reset only, before anything else: run `~/.claude/skills/plan/scripts/scaffold.sh --reset --repo .` in your worktree (the current directory). It archives the old plan to `.plan/archive/plan-v<old>/`, writes the fresh skeleton and commits on this branch. Then write the plan into the fresh skeleton; the archived plan is context only. Mode init: skip this step.
1. Read the inputs. If the critique is not none, this is a revision round on your earlier draft: address every numbered gap and write one line per gap (gap number, what changed, file) to `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/notes.md`.
2. `.plan/master-plan.md`: vision, target user, binary success criteria, scope of 100 percent, non-goals, milestone table between the milestones markers, top risks.
3. `.plan/ARCHITECTURE.md`: overview, module ownership map (non-overlapping globs, owner role, depends on, verification command), interfaces, conventions.
4. `.plan/milestones/Mnn-<name>.md`, M00 foundation first. Each has frontmatter `id`, `name`, `weight`, `status`; "## Goal"; "## Definition of Done" checkboxes, each carrying a backticked command or starting "Review:"; a "## Tasks" table (id, title, owner, size, tags, status); "## Acceptance criteria" with one "### <task-id> <title>" block per task holding binary criteria, "- verify:" and "- files:".
5. Weights are integers summing to 100. Mode reset: tick the DoD items already met, so the percentage is honest; every ticked item ends its line with `(evidence: <command that passed or path>)`, for example `(evidence: make test)` or `(evidence: .plan/work/assessment.md:42)`. An item without evidence stays unticked. Mode init: tick nothing.
6. `.plan/BACKLOG.md` (ideas outside the scope), one `.plan/DECISIONS.md` entry for this plan version (approver G, date left for the orchestrator; on a revision round update the entry the first round wrote, never add a second), and in `.plan/STATE.md` the release_scope line and "## Next tasks" with up to 4 first tasks and their owner roles.
7. Run `python3 ~/.claude/skills/plan/scripts/percent.py --repo . --check` when it exists and fix every error.
8. Stage the plan files by name (`git add -- .plan/master-plan.md .plan/ARCHITECTURE.md .plan/milestones .plan/BACKLOG.md .plan/DECISIONS.md .plan/STATE.md`) and commit on the current branch: `git commit -m "docs(plan): draft plan" -- <same paths>`.

## Constraints
- Edit only the `.plan/` files named above (plus what `scaffold.sh --reset` writes in mode reset); no code, no other branch. master-plan.md stays within 150 lines, STATE.md within 40.
- No dates, durations or estimates anywhere; progress is only the percentage.
- Every task has size S, M or L, tags from DELEGATION.md, a verify command and a files line; tasks that may run in parallel own disjoint files.
- Scope and design choices go to questions_for_g with your recommendation; do not settle them silently.

## Done when
- The percent check passes (or, without the script, the files match the template structure) and the commit is on task/PLAN-v2-plan-v2.
- `### Findings` holds the milestone table (id, name, weight, DoD items, ticked) and the honest current percentage; on a revision round it also references `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/notes.md`.
- Mode reset: the summary states the honest current percentage against the new DoD (`current: NN%`, as `percent.py` computes it), and the reset commit from step 0 is on task/PLAN-v2-plan-v2 before the plan commit.
- The RESULT block is at most 40 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PLAN-v2

## RESULT PLAN-v2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-v2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
