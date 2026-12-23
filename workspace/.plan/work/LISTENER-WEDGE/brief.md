# Brief LISTENER-WEDGE - why the Hub's TLS listener stopped answering

<task>
Read-only diagnosis. On G's Mac the installed Hub (build 6e81ab76, running since the 19:56 GMT install on 21 Nov, pid 25630) keeps collecting in window 23, but since some time between 00:12 and 02:30 GMT on 22 Nov its listener on `0.0.0.0:8443` accepts TCP and never completes the TLS handshake: `serving-check` gets no answer for 120 s ("the Hub service is not serving its configuration on its listener", `src/application/main/pairing.rs:1192`), `openssl s_client` hangs, and connections pile up in CLOSE_WAIT. A 3-second `sample` of the process is at `/Volumes/4TB/dev/jobs/teslatlas-service/listener-wedge-20261122/sample.txt` (29 threads: 12+ tokio workers, hub-window-supervisor, hub-operator-channel and others). The control channel still works (`window status` answers). One outcome: an evidenced explanation of what the listener's accept or TLS task is waiting on (from the sample's stacks and the code path: file and line), whether it can recur after a restart, and the smallest fix as one-outcome task text.
</task>

<rules>
Read the hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show 6e81ab76:<path>` and `git grep` (never check out or build). Read the sample file and `~/Library/Logs/Tesatlas Hub/hub.out.log` (timings only; never print tokens or positions). Do not stop, start, signal or sample the service yourself; no Keychain call, no network call. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/diagnosis.md. End with the RESULT block, at most 6 lines: the cause, recurrence, and the fix.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT LISTENER-WEDGE

## RESULT LISTENER-WEDGE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label LISTENER-WEDGE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
