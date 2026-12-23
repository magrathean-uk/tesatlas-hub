# Brief REV-REPO-03 - independent review of the Home Assistant matrix-contract fix (frozen at bfb1210)

## Context
- Under review: hub branch `task/REPO-03-ha-matrix-rebind` at commit `bfb1210`, checked out at `/Volumes/4TB/dev/worktrees/hub/REPO-03`. Its base is `da4f156`; review only `da4f156..bfb1210` (three files under `home-assistant/`).
- The writer's brief, result and logs: `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-03/` (`brief.md`, `result.md`, `logs/`).

## Task
Review correctness only; skip style. Change nothing. Give evidence (path and line, or a command).
1. `home-assistant/tools/matrix-contract.json`: every bound path is relative to `home-assistant/` and resolves to a tracked file; every recorded hash equals the hash of that file at `bfb1210` (recompute them).
2. `home-assistant/tests/test_matrix_live.py`: the binding test is at least as strict as before the change (it still fails when a bound file changes or is missing), and it now refuses absolute or escaping (`..`) paths. Nothing else about the test was loosened.
3. `home-assistant/tools/gate.sh`: it runs every check it ran before; only assumptions about a standalone repository root changed.
4. No other file changed, and nothing in the change touches behaviour under `custom_components/`.

## Constraints
- Read-only. No edits, commits, pushes or installs. Do not print secrets or process environments. At most 40 lines in the final message.

## Done when
The final message is the RESULT block. `summary:` starts with `verdict: approve` or `verdict: changes-required` and `reviewed: bfb1210`. Each blocking finding is marked BLOCKING with evidence and the exact change required; lesser findings are marked NOTE.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-REPO-03

## RESULT REV-REPO-03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
