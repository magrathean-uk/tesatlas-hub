# ISSUES-B2-TRIAGE - sort the open review issues (read only)

Public repo magrathean-uk/tesatlas-hub (use `gh issue list/view`, read only; never comment, label or close). Hub checkout /Users/owner/dev/source/teslatlas-service/hub at origin/main 2012bb8b (git show/grep only; no build).
About 45 open issues are review findings named `Pnn-Fnn: ...` (issue #9 is the tracker; leave it). Many may already be fixed on main by merged pull requests or by M08 tasks.

For each open finding issue decide one of: FIXED (cite the main commit that fixes it), FIX (still true on main; one line saying where and the smallest change), DECLINE (not reachable or intended; one line why), or DUP (of which).
Group the FIX ones into batches of independent changes by file area (at most 6 batches), each batch small enough for one writer.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md (a table: issue, id, verdict, reason/commit, batch) and the batch list. Correctness only.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ISSUES-B2-TRIAGE

## RESULT ISSUES-B2-TRIAGE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label ISSUES-B2-TRIAGE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
