# Brief M04-T12 (resume) - live-connection outage handling

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first: it explains the restart and how heavy commands run now. Then your task as it was given: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M04-T12-stream-outage.md`, and your own notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/progress.md` and `notes.md` beside it. Your worktree is `/Volumes/4TB/dev/worktrees/hub/M04-T12` (branch task/M04-T12-stream-outage, head 92415fa9, one uncommitted file: the compiling test fix your last run was about to commit). Your queued job `t12-final3` died with the restart before it ran.

Finish it: in one lane entry (label M04-T12) run check, the sc49_jitter test and the other tests of the stream and outage area by name, Clippy (-D warnings) and the repository gates; commit the test fix; finish evidence and the RESULT. The "one final full-gate rerun" of your notes is replaced by this focused run: the lead runs the whole suite at night. Where your notes say PLAN_LOAD_MAX, do not use it.

Done when: the task brief's Done-when holds at your final commit, with that change to the verify list stated in the RESULT.
