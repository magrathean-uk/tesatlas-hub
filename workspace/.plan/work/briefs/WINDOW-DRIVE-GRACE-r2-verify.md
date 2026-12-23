# Brief WINDOW-DRIVE-GRACE round 2, verification repair - make the round compile-clean and its tests pass

<task>
Same worktree and branch (task/WINDOW-DRIVE-GRACE-wdg at 10790dc7). Round 2 (nine commits, rulings in /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE-r2.md, design and table in /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md) was written without a host slot, so it was never run. The lead's first run is in /Volumes/4TB/dev/jobs/teslatlas-service/WINDOW-DRIVE-GRACE-r2-lead2/ (job/log.txt, out/clippy.log, out/t-drive_grace_.log, out/t-collector_resilience.log). Outcome: clippy is clean and every filter below passes. Opus because the failures are in how a held permit follows the gate.
</task>

<context>
What the run showed: `cargo check` passes. Clippy: two `cloned_ref_to_slice_refs` errors in src/collection/window/tests/drive_grace.rs (lines 561 and 573). Tests: drive_grace_ 19 passed, 1 failed (`collector_resilience::drive_grace_collector_run_started_before_expiry_collects_through_the_grace`, the real-path proof for ruling 1); collector_resilience 18 passed, 5 failed: that same test and four tests that exist on main and passed there (`..._network_loss_and_restart_keep_every_committed_observation`, `..._open_window_lets_the_run_start_and_stop`, `..._unchanged_polls_after_a_restart_write_nothing`, `..._window_expiry_mid_run_fences_writes_and_ends_the_run`), all at src/collection/collector/tests/supervised_restart.rs:144. collection_window (58), window_resume (35), fleet_admission (9), import_seam_coverage (7), seam_repair_handback (14) and p05_f04 (2) pass.
</context>

<instructions>
1. The four tests from main are the contract for a window with no grace: do not change their assertions or the helper at supervised_restart.rs:144 to make them pass. Find what round 2 changed in the product (a held permit asking the gate on every check, the permit's runtime deadline, the gate reading the store at expiry) that breaks a normal run's start, stop or expiry, and fix the product so a window without a grace behaves exactly as on main.
2. Then make the real-path grace test pass by fixing the product or, if the test itself is wrong, the test; say which and why.
3. Fix the two clippy errors.
Keep every ruling of round 2 in force; no new behaviour.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Lane entries as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/WINDOW-DRIVE-GRACE-v-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; this run has a host slot set aside, so an entry should start within a few minutes. Run the two failing filters first (`cargo test --locked --lib collector_resilience`, `drive_grace_`), then the full acceptance once. No slot after all: commit and report `status: done-unverified` with the commands not run. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings`, `cargo test --locked --lib` with the filters drive_grace_, collection_window, window_resume, collector_resilience, fleet_admission, import_seam_coverage, seam_repair_handback, p05_f04 and inherited_drive (each more than zero tests). The four repository gates pass. Commits with pathspecs. Append what was wrong and the fix to the notes.
</acceptance>

<output>
End with the RESULT block, at most 8 lines.
</output>
