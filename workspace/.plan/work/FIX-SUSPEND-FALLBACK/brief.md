# Brief FIX-SUSPEND-FALLBACK - a drive start is not missed when the stream is unusable

On the owner's Hub a drive started at <date and time of drive> (TeslaMate) but the Hub saw it only later, when its suspension (the idle period that lets the car sleep) ended: "from suspended to suspended reason suspension_ended_still_online", then "use_evidence_snapshot" -> driving. During the suspension the Legacy stream was the only watcher, and every stream attempt ended reason_class column_count (protocol), so the start went unseen and part of the drive was lost. The column fix is on task/FIX-STREAM-COLUMNS-stream; this task makes the collector robust when the stream is unusable for any reason.
Do (from main): while a vehicle is suspended and its stream is in outage for protocol or refusal reasons (not plain network loss), end the suspension early and fall back to the normal online polling cadence, as if no stream watcher existed; record the reason in the transition log. Do not wake a sleeping (asleep/offline) car: only the suspended-but-online state changes. Tests: suspended + stream protocol outage -> polling resumes within one poll interval; suspended + healthy stream -> suspension kept; asleep car -> no wake request.
Files: the collector state machine and its tests only (find them from the transition reasons named above).
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md rule 13. No Tesla traffic from tests. Notes in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-SUSPEND-FALLBACK/notes.md. End with the RESULT block.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-SUSPEND-FALLBACK

## RESULT FIX-SUSPEND-FALLBACK
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-SUSPEND-FALLBACK/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-SUSPEND-FALLBACK/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label FIX-SUSPEND-FALLBACK -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
