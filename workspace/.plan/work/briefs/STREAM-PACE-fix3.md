# Brief STREAM-PACE fix - the stall test against the existing backlog rule

<task>
Worktree /Volumes/4TB/dev/worktrees/hub/STREAM-PACE, branch task/STREAM-PACE-sp at bd1066a9. Everything else in round 2 passes (check, clippy, stream_pace_ 4 of 5, collector 847, the stop and drain filters). One test fails: `tesla_stream::read_loop_tests::stream_pace_a_stall_with_2000_frames_queued_keeps_the_run` at read_loop_tests.rs:1497: at frame 196 (about 65 s of frames at 333 ms) it receives frame 0 again. Likely cause: the existing backlog rule (test `a_backlogged_stream_gives...`) ends a stream session whose consumer has not drained for about 60 s, the run reconnects, and the test peer, which sends from frame 0 on every connection, starts again. Outcome: the test states the real behaviour and passes.
</task>

<instructions>
Lead ruling: the backlog give-up rule stays as it is on main (do not change product code to keep a session alive through a longer stall). Rewrite the test so it proves what the 2048-frame channel is for: (a) during a consumer stall shorter than the give-up limit, every frame is queued and committed once, in order, and the run never ends with QueueFull, even with more than 40 frames queued (the old capacity); (b) when the give-up does end the session, the frames already queued are still delivered once and in order after the reconnect, and the peer does not resend old frames on the new connection (make the test peer continue from where it stopped). Confirm the give-up rule's real limit in the code and use it, with a margin, in the test. If the code shows the give-up drops queued frames, stop and report that as `status: blocked` with file and line instead of changing it.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/sp$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/SP-fix3-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: clippy --all-targets -D warnings, `cargo test --locked --lib` filters stream_pace_, tesla_stream::read_loop_tests and a_backlogged_stream_gives (each more than zero tests). Four repository gates pass. One commit with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>
