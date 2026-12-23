# Brief REV-CX-RECHECK-PG2 - re-check of PG-2's consistency repair, with COLLECT-GATE merged

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show, git diff and git grep; do not check out, switch branches or build.

PG-2, branch task/PG-2-pg2 frozen at 3465c17d; the repair since your pair review is `git diff 4f4e78d7..3465c17d`. COLLECT-GATE is frozen at f2ab878f (done; your pair review closed its own findings). Your findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/findings.md. The lead's ruling: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/PG-2-r3.md (seam and stored rows from one snapshot; no write lock while planning; PlanBasis item 5 moved to PG-4) and briefs/PG-2-r4.md (the window rebind caller). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. Lead and author lanes at 3465c17d: check and clippy clean; pg2_ 7, handback 60, seam_physical_route_ 16, import_seam 134, design_later_60_ 12, kept_archive 23, live_delta_ 5, rebind 5 pass.

Last round for PG-2. Correctness and fence only, no style. For the pair's open read P2 and PG-2's write-lock P2 say CLOSED or OPEN with file and line, judged with both branches merged. Then report only new P1 or P2 defects the repair introduces, with a concrete failure; in particular whether the hand-back can now loop (a busy collector making every attempt conflict) or publish nothing for a long time, and whether the window rebind's restatement changed on a quiet store.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-PG2/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-RECHECK-PG2

## RESULT REV-CX-RECHECK-PG2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-PG2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-PG2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-RECHECK-PG2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-PG2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
