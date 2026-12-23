# Brief WGE-a - drive-grace edges in the window gate and supervisor

<task>
Hub worktree from integ/20261121d (db395b0f: main 6e81ab76 plus STREAM-PACE, WINDOW-DRIVE-GRACE, M03-T27a and FLAKE-TIMING; it lands on main after tonight's suite). The last review of drive grace (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WDG-B/findings.md) left four edges in the gate and the supervisor. One outcome: each has a test that fails on db395b0f and passes after the fix:
1. Finding 5 (supervisor.rs:115-120, 151-155, 177-182): the hand-back gap ends at the tick's own reading, not the wall reading taken before the tick, so a slow tick cannot shorten the gap.
2. New P2 (gate.rs:140-146): the grace end is journalled before other held permits are woken, so no permit reports a cut before the end is durable.
3. New P2 (gate.rs:230-235, 304-307, 410-422): a held permit's captured reading never acts on a successor grant that now occupies the gate.
4. Finding 3 (gate.rs:274, 304-307, 349-364): a held permit's observation under a corrected clock cannot extend or end the window wrongly.
</task>

<scope>
Files: `src/collection/window/gate.rs`, `src/collection/window/supervisor.rs` and their tests. Not `controller.rs` (another writer holds it; its two edges come in a later task) and not `src/api/fleet_api/egress.rs` (another writer). Keep every gate function that egress.rs calls at its current signature; if a fix needs to change one, stop and report `status: blocked` with file and line. Normal windows (no grace field) behave exactly as today: the signed end holds.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/WGE-a-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Four new tests under one filter `window_grace_edge_` (more than zero tests), each shown failing on db395b0f in your notes and passing after. Still passing: the drive-grace and window filters the integration carries (name the ones you ran), `handback`, `window_gate`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/WGE-a/notes.md: each fix in one line with its test. End with the RESULT block, at most 8 lines.
</output>
