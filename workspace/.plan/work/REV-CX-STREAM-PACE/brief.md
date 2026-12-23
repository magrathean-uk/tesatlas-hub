# Brief REV-CX-STREAM-PACE - Tier A review of the stream commit durability and queue change

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STREAM-PACE frozen at 01c4e0d2, base main 4173bbbd (commits 0c6658de durability, 2020e731 timing, 01c4e0d2 capacity). Brief with the lead's decisions: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/STREAM-PACE.md. Why: /Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-STREAM-LAG/answer.md. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md.
Read with git show, git diff 4173bbbd..01c4e0d2, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Durability: the stream writer's connection now commits ordinary frames at `synchronous = NORMAL` (WAL) and the existing 5 s flushed commit at `FULL` with `fullfsync`. Is the stated guarantee still true: every committed frame survives a process crash, and a power cut loses at most the frames since the last flushed commit? Can the pragma leak to another connection or stay at NORMAL for a commit that must be durable (the last frame of a run, a lifecycle change such as a drive or charge closing, the watermark, a window closing and its hand-back, a checkpoint)? Does any other code assume a stream frame is on disk once committed (hand-back coverage, acknowledgements to the car or to Tesla, the write fence and loss fence in src/collection/collector/streaming.rs)?
2. After a power cut that loses the last unflushed frames: does the Hub reopen to a consistent state (WAL intact, no torn lifecycle state, watermarks not ahead of data), and is the loss recorded as a gap rather than silently bridged?
3. Queue: the stream event channel grows from 40 to 768. Memory bound per vehicle, and does any timeout, backpressure or loss accounting assume the old size (the producer's 10 s wait, the drain batch of 16, shutdown draining within the shutdown budget)?
4. Timing code: no payload or location in the new log fields; the measurement does not add blocking work to the collector loop.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-STREAM-PACE

## RESULT REV-CX-STREAM-PACE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-STREAM-PACE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STREAM-PACE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
