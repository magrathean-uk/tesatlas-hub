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
