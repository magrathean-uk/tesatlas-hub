# Brief STREAM-STOP-ALLOWANCE round 2 - the collector's stop uses the time the supervisor really gives it

<task>
Hub worktree from integ/20261121d (db395b0f). Remainder of finding 1 of /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-STREAM-PACE/findings.md, recorded when STREAM-PACE's last fix landed (896ee733; notes /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-PACE/notes.md; BACKLOG "STREAM-STOP-ALLOWANCE"): the supervisor passes a shorter stop allowance than the collector assumes, so the stop's gap write can run past the time the supervisor waits and be cut. One outcome: the allowance the supervisor grants reaches the collector's stop through `slot.stop` (src/runtime/operator/authority.rs, about line 802), and the stop's gap check and gap write budget use that real remaining time; a stop whose allowance is too short for the gap write records the earlier stop and says so, never a gap it did not write.
</task>

<scope>
Round 2, same worktree and branch. Round 1 stopped on scope (notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-STOP-ALLOWANCE/notes.md); the lead widens it to the route your notes name, with no shared global value: `src/collection/window/supervisor.rs` (CollectorSlot::stop, about line 31; another task changed lines 115-182 of this file, leave those), `src/application/main/macos_service.rs` (the stop message, about lines 786 and 820), `src/collection/collector/terrain.rs` (the collector entry points), plus the files below.
Files: `src/runtime/operator/authority.rs`, the collector's stop path that consumes the allowance (the STREAM-PACE files: `src/collection/tesla_stream/streaming.rs`, `src/collection/collector/owner_supervision.rs`, `tick.rs`, `scheduler.rs`, `collector_state.rs`, only those needed) and their tests. Another branch (ISS106a) adds code to authority.rs and owner_supervision.rs for the lineage rebase request; stay away from that code path and keep your change to the stop allowance. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/STREAM-STOP-ALLOWANCE-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
A new filter `stream_stop_allowance_` (more than zero tests): a supervisor allowance shorter than the collector's default reaches the stop and bounds the gap write; a too-short allowance records the earlier stop and logs it; the normal allowance behaves as today. Still passing: the STREAM-PACE filters (name them), `live_delta_`, `handback`, `runtime::operator`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/STREAM-STOP-ALLOWANCE/notes.md: the plumbing and the tests. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT STREAM-STOP-ALLOWANCE

## RESULT STREAM-STOP-ALLOWANCE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-STOP-ALLOWANCE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-STOP-ALLOWANCE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label STREAM-STOP-ALLOWANCE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STREAM-STOP-ALLOWANCE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
