# Brief REV-CX-R3 - one re-check and one review

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show and git diff; do not check out or build.
- M06-T21 re-check: findings F2, F3 and F4 in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-B3-STORAGE/findings.md. Repair: 8f36afd4..ce509f62 on task/M06-T21-t21. Is each closed, and did the repair add a new correctness defect?
- FIX-B2 review: commits 1e9fc472 (#48), cc06195a (#49), a71d5f35 (#81), d897a6e2 and 4549b8f3 on task/FIX-B2-b2, plus the merge 20425370 and its schema v82 rung (task/M08-T30-t30 itself was already approved; review only what this branch adds on top of it). Collector retry pacing, inventory state and an account-row migration. Read each issue with gh issue view N --repo magrathean-uk/tesatlas-hub (read only). Is each issue fixed, and is the migration safe on an existing v81 store (idempotent, no data loss, restart mid-migration)?
Report only P1/P2 defects with file, line and a concrete failure. No style, no new scope. One pass.
Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R3/findings.md: per change, verdict, then findings.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-R3

## RESULT REV-CX-R3
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R3/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R3/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-R3 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
