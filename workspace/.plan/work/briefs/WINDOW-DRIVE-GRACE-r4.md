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
