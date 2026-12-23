# Brief COLLECT-GATE round 3 - the tests compile

<task>
Same worktree and branch (task/COLLECT-GATE-cg, head 3d65aafd; notes /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md and briefs COLLECT-GATE-r2.md). The lead's lane: the library builds, the tests do not: `error[E0308]: mismatched types` at `src/collection/collector/tests/write_guard.rs:1126:9` and `error[E0502]: cannot borrow bed.identities.deferred_publication as immutable because it is also borrowed as mutable` at `src/collection/collector/tests/fix_round_c3.rs:1682:13`. One outcome: the tests compile and round 2's acceptance holds (the two new `collect_gate_` tests fail on 20c9b95b's code and pass now; the round-1 five pass; `c9_`, `live_delta_`, `handback`, `tick`, `intake_latency`, `p3bf2`, `fleet_loop`, `r56g` pass).
</task>

<scope>
Files: the collector tests (`src/collection/collector/tests/*.rs`), and `tick.rs`, `owner_supervision.rs`, `fleet_supervision.rs` only if a test shows a real defect there. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/COLLECT-GATE-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
As above; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md. End with the RESULT block, at most 5 lines.
</output>
