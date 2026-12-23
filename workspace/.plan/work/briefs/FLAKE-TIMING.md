# Brief FLAKE-TIMING - three timing tests stop failing on a busy Mac

<task>
Hub worktree from integ/20261121d (a57b78d5: main 6e81ab76 plus STREAM-PACE, WINDOW-DRIVE-GRACE and M03-T27a). Several writers and the night suites now share this Mac, and three tests that bound wall-clock waits fail under load and pass alone (BACKLOG HUB-FLAKE-TIMING and DEC-139): `c9_worker_scheduling_condition_backoff` and `c9_worker_stop_at_waits` in `src/collection/collector/tests/b3_c9_w.rs`, and `collection_window_operator_observation_is_supervised_for_its_whole_life` in `src/runtime/operator/tests.rs`. One outcome: each asserts its behaviour without depending on how fast the scheduler runs (paused tokio time, event-driven waits, or bounds taken from the code's own constants), and each passes 10 of 10.
</task>

<scope>
Files: those two test files, and a test helper beside them if needed. No production change. If a test fails because the production code has a real timing defect, stop and report it with file and line (`status: blocked`).
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FLAKE-TIMING-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: each of the three tests run 10 times by exact name, all pass; the filters `c9_` and `runtime::operator` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/FLAKE-TIMING/notes.md: what each test waited on before and what it waits on now. End with the RESULT block, at most 6 lines.
</output>
