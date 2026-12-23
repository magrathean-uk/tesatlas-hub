# Brief REV-M00-T17 - review M00-T17 on task/M00-T17-lock-spawn-release

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: readonly (read-only sandbox, detached at the head of task/M00-T17-lock-spawn-release).
- Base branch: `current`; `current` means the branch checked out in `/Users/owner/dev/source/teslatlas-service` (`git -C "/Users/owner/dev/source/teslatlas-service" symbolic-ref --short HEAD`). Diff: `git diff --stat <base>...HEAD`, then `git diff <base>...HEAD`. An empty diff means the author's work is not on the branch: verdict changes-required with that as the only required change.
- Acceptance criteria: the block whose heading starts "### M00-T17" under "## Acceptance criteria" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`, with its "- verify:" and "- files:" lines; also that file's "## Definition of Done".
- Module rules: the matching row, Interfaces and Conventions in `.plan/ARCHITECTURE.md`.
- Author's report: `.plan/work/M00-T17/result.md`, read from `/Users/owner/dev/source/teslatlas-service` when missing here.
- Repository conventions: AGENTS.md at the root and in the directories the diff touches.

## Task
1. Open the criteria, then the diff. Mark each criterion met, not met or untestable, with `path:line`.
2. Check the DoD items this task claims to close.
3. Security: secrets or tokens, injection (shell, SQL, path, template), permissions and file modes, unsafe deserialisation, new or upgraded dependencies (justified, pinned, licence).
4. Maintainability: naming, duplication, error handling, tests that assert behaviour, dead code left behind.
5. Scope creep: every changed path must match the task's files line; list each one that does not.
6. Run the verify command from the criteria block; record pass or fail and the first failing lines inside the RESULT block.
7. Run `git rev-parse HEAD` in your worktree; that full sha goes on the summary's `reviewed:` line.

## Constraints
- Read-only: never edit, stage, commit, checkout, switch, rebase or stash; never fix anything yourself.
- You run in the read-only sandbox. A verify command the sandbox blocks, or that cannot run without dependencies or network, is reported under risks as "blocked by sandbox" or "not runnable" with the command, never worked around. Blocked or not runnable is not a failure; `merge.sh --verify` is the gate.
- Judge against the criteria and the architecture, not taste; raise style only where it breaks the stated conventions.
- Every required change is concrete: `path:line`, the problem, the fix.

## Done when
- The RESULT `summary:` starts with two fixed lines, then the findings in up to 3 lines:
  `summary:`
  `verdict: approve` or `verdict: changes-required` (one of the two, nothing else on the line)
  `reviewed: <full sha of the branch head you reviewed, from git rev-parse HEAD in your worktree>`
  merge.sh reads these two lines: a verdict other than approve, or a sha that is not the branch head, blocks the merge.
- `### Findings` holds the criteria checklist, then a numbered list of required changes (`path:line`, problem, fix), then optional suggestions marked non-blocking.
- The verdict is changes-required whenever a criterion is not met, the verify command ran and failed, a security issue exists or scope creep is unexplained.
- status is done whenever the review itself completed, whatever the verdict; the verdict lives in the summary. Use partial or blocked only when the review could not be completed.
- The RESULT block is at most 60 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M00-T17

## RESULT REV-M00-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M00-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
