# Brief WINDOW-DRIVE-GRACE round 4 - edges of the changed approach

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/WINDOW-DRIVE-GRACE, branch task/WINDOW-DRIVE-GRACE-wdg at b054e8c4. The fresh review of the changed approach (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/findings.md) keeps the approach and finds clock, crash and coverage edges. Lead ruling: fix the five items below, each proved by a test that fails on b054e8c4 and passes after; keep each change small and inside the window and grant modules. Outcome: once observed, an end can never be undone, the grace closes within one tick of the drive's end, and the hand-back never counts uncollected time.
</task>

<instructions>
1. Latch the end (review P1 gate.rs:165, P2 gate.rs:274): the first instant the gate or a held permit observes the signed end or the hard end (signed end plus grace) is recorded once and used for the journal, the refusal and the controller's decision; never re-derive it from a later clock read. Once the hard end has been observed the gate never enters or re-enters the grace, whatever the wall clock does after. Tests: the clock passes the hard end and then rolls back inside the grace while the gate awaits the controller, and the gate stays closed; a held permit observes the end, the clock is corrected, and the journal keeps the observed end.
2. One tick (review P1 controller.rs:920): in the grace, the Hub stops collecting within one tick of the recorded drive's end. Time each tick from the start of the previous one, or bound the time probe by what remains of the tick, so a slow probe plus the supervisor sleep cannot add a second tick. Test: a slow probe and a drive that ends just after a tick close the window within one tick.
3. Start-up refusal (review P2 controller.rs:1664): when start-up refuses to resume a grace, journal the end durably before any other step, so a second restart cannot reopen it. Test: refusal, a crash before the closing state is durable, a restart: the window stays closed.
4. Hand-back (review P2 supervisor.rs:153): the pause between the signed end and the grace run's start is not collected coverage; hand it back as a gap. Test: the hand-back after a grace shows that gap and nothing more.
5. Grant field (review P3 grant.rs:38): refuse an explicit JSON null for the grace field; an absent field stays valid and grants without it verify byte-identically as before. Test.
Also confirm in one line of notes that a resume after a restart needs the same recorded drive still open (not a new drive); if it does not, add that check and a test. Out of scope by lead ruling: review P1 egress.rs:169 (a response in flight at the end, the same as main at the signed end; backlog) and P2 gate.rs:110 (a resume after failed journal writes stays inside the signed grace and needs a fresh open-drive reading).
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/wd$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/WDG-r4-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters drive_grace_, collection_window, window_resume, collector_resilience, fleet_admission and handback (each more than zero tests, all pass). Four repository gates pass. Commits with a pathspec; the design notes and test names in /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT WINDOW-DRIVE-GRACE

## RESULT WINDOW-DRIVE-GRACE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WINDOW-DRIVE-GRACE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WINDOW-DRIVE-GRACE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label WINDOW-DRIVE-GRACE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WINDOW-DRIVE-GRACE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
