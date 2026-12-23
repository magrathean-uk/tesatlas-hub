# Brief M00-T17 - implement Make the lock wrapper release the lock when its command cannot start

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: branch. Branch: task/M00-T17-lock-spawn-release (your worktree is the working directory).
- Acceptance criteria: the block whose heading starts "### M00-T17" under "## Acceptance criteria" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`, with its `- verify:` and `- files:` lines.
- Module rules: your module's row in `.plan/ARCHITECTURE.md` (paths, depends on, verification command) and its Interfaces and Conventions sections.
- Files you own: scripts/dev/with-heavy-build-lock.sh scripts/dev/test-with-heavy-build-lock.sh
- Review to address first: /Users/owner/dev/source/teslatlas-service/.plan/work/M00-T17/review-r1.md (a result file path or an instruction).
- Repository conventions: CLAUDE.md and AGENTS.md at the root.
- A relative input path missing from your worktree is read from `/Users/owner/dev/source/teslatlas-service/<path>`.

## Task
1. If the review is a file path, read it and address every numbered item before anything else; each item ends up fixed, or answered with a reason in the RESULT. If it is not a path and not none, it is the instruction itself (for example a rebase onto the base branch with conflicts resolved): carry it out first.
2. Read the criteria and the module row. If a criterion is ambiguous, contradicts the architecture or needs files outside your ownership, stop and report blocked with the exact question.
3. No block for M00-T17: proceed only for a mechanical removal (`git rm` of the owned paths plus `.plan/CLEANUP.md` rows: path, reason, evidence, approved, commit, with commit written as `pending`; the orchestrator fills the sha after the merge); otherwise report blocked.
4. Implement the smallest change that meets every criterion, with tests where the criteria or the module conventions call for them.
5. Run the verify command from the criteria block until it passes; also run the module verification command when it differs. Without a criteria block, the module verification command is the verify command.
6. Commit in small conventional commits on the current branch with an explicit pathspec, for example `git add -- <paths>` then `git commit -m "feat(scope): title" -- <paths>`.

## Constraints
- Edit only paths matching the owned files. Never touch `.plan/`, other modules or shared config unless it is listed there.
- Never `git add -A`, `git add .` or `commit -a`; never push, merge, switch branches, create tags or rewrite published commits. Rebase only when the review asks for it.
- No new dependencies unless the criteria name them. No secrets, tokens or credentials in code, tests or commits.
- Do not change an interface listed in ARCHITECTURE.md; raise the need as a question instead.
- Nothing beyond the criteria; note follow-ups under risks.

## Done when
- Every criterion is met and the verify command passes on the committed branch head (verification shows the command and pass).
- `git status --porcelain` in the worktree is empty.
- changes lists every committed file; the summary marks each criterion met; with a review, each item is listed as fixed or answered.
- The RESULT block is at most 60 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M00-T17

## RESULT M00-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
