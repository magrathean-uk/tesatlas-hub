# Brief M05-T09 - every audit area maps to own code, a landed rewrite or a rule-1 exclusion

<task>
Read-only on code; paper only. M05's first Definition of Done item (`/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`) is open because `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md` has no DEC-070 column. One outcome: a filled copy of the gap list where every audit area has exactly one DEC-070 entry with evidence, plus the text of the rule-1 exclusion decision for areas 9, 10, 12 (projection) and 14.
</task>

<inputs>
The gap list above; DEC-070 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: schema, read SQL and documented deployment facts are fair inputs); the M05 milestone file (section "M05-T03"); the own-code passes and reviews under `/Users/owner/dev/source/teslatlas-service/.plan/work/` (`REV-M05-OWN`, `REV-M05-T03`, `REV-M05-T03-12-O`, `REV-M05-T03-12-X`, `REV-M05-R912-O`, `REV-M05-R912-X`, `REV-M05-R15`, `M05-T03`, `M05-T03-12`); hub history read with `git -C /Users/owner/dev/source/teslatlas-service/hub log`, `git grep` and `git show` (never check out or build). Never open TeslaMate's source.
</inputs>

<output>
Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T09/gap-list.md` (the gap list with a DEC-070 column: "own code" with the pass or review that shows it, "rewrite landed" with the hub commit, or "rule-1 exclusion" naming the schema, read SQL or documented fact it rests on; anything that fits none is marked "open" with the reason) and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T09/dec-proposal.md` (the exclusion decision as facts, decision and approver lines, in the DECISIONS.md style). UK English, no em dashes. End with the RESULT block, at most 6 lines: how many areas fall in each class and any marked open.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M05-T09

## RESULT M05-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M05-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T09/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
