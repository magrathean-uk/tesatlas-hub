# Brief COLLECT-GATE - a poll tick never waits for the publication gate to commit

<task>
Hub worktree from integ/20261121d (db395b0f). Diagnosis: /Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md (read sections 1, 2 and 4 and fix F1). On G's Hub the hand-back publication after each service start or window close holds the publication gate for 32 to 52 minutes, and a poll tick waits for that gate with no time limit (`src/collection/collector/tick.rs:1083`) before its durable commit, so the next window collects nothing for up to 37 minutes (window 22: <charge-time>, a charge curve lost). One outcome: a tick's durable commit of what it read never waits for the publication gate; only the compatibility publication that follows needs the gate, and when the gate is busy that publication moves to a later tick (none lost, none run twice), so polling and stream reconciliation continue while a hand-back publishes.
</task>

<scope>
Files: `src/collection/collector/tick.rs` and its tests. Not `streaming.rs`, `owner_supervision.rs` or `authority.rs` (other branches change them now). If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/COLLECT-GATE-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `collect_gate_` (more than zero tests): with the gate held by another holder, a tick commits its snapshot within its normal bound and the loop reaches the next tick; the deferred compatibility publication runs once after the gate is released; a tick with the gate free behaves as today; the queued publications survive a restart between the commit and the publication. Still passing: `c9_`, `live_delta_`, `handback`, `tick`, `intake_latency`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md: what waits on the gate now and what does not, and the tests. End with the RESULT block, at most 6 lines.
</output>
