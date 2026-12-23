# Brief STREAM-PACE last fix - three stop and drain edges at the review cap

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/STREAM-PACE, branch task/STREAM-PACE-sp at 1ce6813e. Both review rounds are spent. The last re-check (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-STREAM-PACE/findings.md, "New findings" 1 to 3) closes six of seven earlier findings and finds three P2 edges in the new stop and drain code. Lead ruling: one bounded fix for exactly these three, each proved by a test that fails on 1ce6813e and passes after; there is no further review, so keep each change small and local. Outcome: no queued frame or control event is lost or falsely covered on these three paths.
</task>

<instructions>
1. Finished producer, last control event (finding 3): sample the producer's completion before the emptiness of its queue (main's order), so an event queued before the producer exits always reaches the normal event handler. Test: a producer that queues `AuthRejected` and exits in the window between the two checks; the credential path sees it.
2. Settings stop with a finished tail (finding 2): before a settings change disables or removes a car whose stream producer has finished, drain that stream's queued tail through the normal path while the car is still eligible (as main did in one call), or record a gap from the first unwritten frame; pick the smaller change. Test: enabled car, finished producer, tail larger than one drain batch, car disabled between batches; every queued frame is committed once and in order, or a gap covers exactly the unwritten ones.
3. Orderly stop gap (finding 1): coverage must never claim the time of a dropped frame. Commit the gap before the tail is discarded, or keep the stop record at the last durable frame when the gap cannot be written; log "gap recorded" only after its commit; a failed gap write reaches the lease-release decision as a failure, not as the earlier `Recorded`. Write the stop gaps of all streams in one transaction and only while the stop allowance remains (check the remaining time first, measured from the stop signal the supervisor passes). Test: the gap transaction fails (lock held past the busy timeout) and coverage still ends at the last durable frame; three streams with full tails stay inside the allowance.
Do not change the 2048-frame channel, the 20 s frame allowance, the commit-timing logs, the flushed flag or synchronous FULL. Do not touch other modules. If a fix needs a change outside streaming.rs, owner_supervision.rs, tick.rs, scheduler.rs, collector_state.rs and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/spl$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/SP-last-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: clippy --all-targets -D warnings, `cargo test --locked --lib` filters stream_pace_, collection::collector, tesla_stream::read_loop_tests and a_backlogged_stream_gives (each more than zero tests, all pass). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md naming the three tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT STREAM-PACE

## RESULT STREAM-PACE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-PACE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-PACE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label STREAM-PACE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-PACE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
