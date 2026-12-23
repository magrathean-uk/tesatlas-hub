# Brief WGE-b - drive-grace edges in the window controller

<task>
New hub worktree from task/WGE-a-wga (8f30ca84: integ/20261121d plus the gate and supervisor edges; notes /Users/owner/dev/source/teslatlas-service/.plan/work/WGE-a/notes.md). The last review of drive grace (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WDG-B/findings.md) left two edges in the controller. One outcome: each has a test that fails on 8f30ca84 and passes after:
1. Finding 2 (P1, controller.rs:922-948): while the end-of-drive probe blocks (its DNS resolution runs before the five-second receive timeout starts), the gate stays open; no new permit is granted from the moment the probe starts until its answer is in, and a probe that does not answer within its bound counts as "not driving".
2. New P2 (controller.rs:893-917, 1129-1145): after a wall-clock correction, a grace refusal never claims coverage for time that has not passed; the coverage it records ends at the last reading the window actually observed.
</task>

<scope>
Files: `src/collection/window/controller.rs` and the window tests (`src/collection/window/tests/drive_grace.rs` or a sibling). Another branch (ISS106a) adds about 16 lines to controller.rs for the lineage rebase request; stay away from that code path and keep your change local to the probe and the grace refusal. Not `gate.rs`, `supervisor.rs` or `egress.rs` unless a test cannot be written otherwise (then name why in your notes). If the outcome needs another file, stop and report `status: blocked` with file and line. Normal windows (no grace field) behave exactly as today.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/WGE-b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Two new tests under `window_grace_edge_`, shown failing on 8f30ca84 in your notes and passing after; WGE-a's four still pass. Still passing: `drive_grace`, `collection::window`, `handback`, `window_gate`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/WGE-b/notes.md: each fix in one line with its test. End with the RESULT block, at most 6 lines.
</output>
