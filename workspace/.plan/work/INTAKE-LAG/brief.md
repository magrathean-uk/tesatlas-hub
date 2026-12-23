# Brief INTAKE-LAG - why the Hub's intake falls behind in window 22

<task>
Read-only diagnosis. The Hub installed on this Mac (build 6e81ab76, hub main) is collecting in window 22 (<charging session>). `tesatlas-hub --config "$HOME/Library/Application Support/Tesatlas Hub/config.toml" window status` reports intake latency for this window: p95 about 1.5 s against a 250 ms target, 10% of observations over target, and a maximum of 2,253 s. `~/Library/Logs/Tesatlas Hub/hub.out.log` shows "Tesla stream ingestion queue is falling behind ... queue_lag_ms=5000-13600 diagnosis=local_stream_processing_lag" every few minutes, and the live stream resumed only at <time> (a 53-minute source gap after the <time> open). The Mac is heavily loaded (load about 30 to 40, other projects' processes plus build slots; swap about 8 GB). One outcome: a short, evidenced explanation of (1) where the time goes between admission and durable commit (code path with file and line), (2) what the 2,253 s maximum was, (3) why the stream started 37 minutes after the window opened, and (4) whether any of it loses data or only delays it; then the smallest fixes worth making, each as one-outcome task text.
</task>

<rules>
Read the hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show main:<path>` and `git grep` (never check out or build). Read the Hub's logs and run only the read-only `window status` above; never stop, start or signal the service, never open its database for writing (read-only `sqlite3 "file:...?mode=ro"` is allowed), no Keychain call, no network call. Never print tokens or positions. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md. End with the RESULT block, at most 8 lines: the four answers in one line each and the fixes proposed.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INTAKE-LAG

## RESULT INTAKE-LAG
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label INTAKE-LAG -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
