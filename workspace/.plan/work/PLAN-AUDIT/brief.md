# Brief PLAN-AUDIT - the true open task list

<task>
Read-only. The task tables in `.plan/milestones/M02-*.md` to `M09-*.md` are stale: for example M09-T22, M06-T21 and M08-T35 to T41 show todo but are on hub main. One outcome: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-AUDIT/open.md` lists every task that is really still open across M02 to M09 and the BACKLOG sections "Now", "EGRESS-RESPONSE-END", "WINDOW-GRACE-EDGES", "STREAM-STOP-ALLOWANCE" and "FIX-UPGRADE-RO2", one line each: id; one-sentence outcome; files it would touch; depends on; needs G, his phone or the live takeover (yes or no, and why); size; and the evidence that it is open (no commit on hub main, or a work folder without a landed result). Then, for M05, which Definition of Done items remain and the smallest tasks that would close them. Then a short list of milestone rows that are done but still show todo, with the commit that did them.
</task>

<inputs>
`/Users/owner/dev/source/teslatlas-service/.plan/STATE.md`, `.plan/DECISIONS.md` (DEC-240 onward), `.plan/milestones/*.md`, `.plan/BACKLOG.md`, `.plan/work/*/result.md` and `notes.md`, and the hub history read with `git -C /Users/owner/dev/source/teslatlas-service/hub log --oneline main`, `git grep` and `git show` (never check out, switch or build). Already known open, list them without re-deriving: ISS106a, ISS106b, ISS106c (issue #106), M03-T27b to T27e and M03-T28a to T28c, the live takeover M09-T07 and the release (reserved to G).
</inputs>

<rules>
Edit nothing except the output file. You may use up to four Haiku Explore subagents, one per group of milestones. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
The file above. End with the RESULT block, at most 8 lines: the count of open tasks, how many need G, and the five open tasks that need neither G nor the takeover and touch no files of ISS106, M03-T27/T28, EGRESS-RESPONSE-END or FLAKE-TIMING.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PLAN-AUDIT

## RESULT PLAN-AUDIT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-AUDIT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-AUDIT/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label PLAN-AUDIT -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-AUDIT/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
