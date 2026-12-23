# Brief CHARGE-SEGMENT-ENERGY round 3 - the idle-vehicle case

<task>
Same worktree and branch (task/CHARGE-SEGMENT-ENERGY-cse, head 8826e4ad; notes /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md; ruling in briefs/CHARGE-SEGMENT-ENERGY-r2.md). The lead's lane at 8826e4ad: check and clippy pass; `handback` 58, `live_delta_` 5, `geofence` 13, `coverage` 19 pass; `charge_segment_energy_` 8 of 9 and `lifecycle` 389 of 390: `charge_segment_energy_an_idle_vehicle_that_plugs_in_between_windows_counts_its_counter_once` panics at `src/runtime/lifecycle/charge_segment_energy_tests.rs:92`: rows `[Some(5.0), Some(6.0), Some(9.56)]` against the expected `[5.0, 9.56]` (three rows, not two). One outcome: that case records its counter once (find whether the extra 6.0 row is a real defect in the new idle-vehicle hand-back event or a wrong expectation, and fix that one with the reason in your notes), and all nine `charge_segment_energy_` tests and `lifecycle` pass.
</task>

<scope>
Files as round 2: `src/runtime/lifecycle/` and `src/storage/db/collection_coverage.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/CHARGE-SEGMENT-ENERGY-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`charge_segment_energy_` 9 of 9; `lifecycle`, `handback`, `live_delta_`, `geofence`, `coverage` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md. End with the RESULT block, at most 5 lines.
</output>
