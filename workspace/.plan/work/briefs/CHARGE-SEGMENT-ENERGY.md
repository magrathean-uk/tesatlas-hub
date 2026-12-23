# Brief CHARGE-SEGMENT-ENERGY - a charge recorded from the middle reports only its own energy

<task>
Hub worktree from integ/20261121d (db395b0f). Real result on G's Hub, <charge-details>: a record that began mid-session counted energy added before it began, so two Hub records sum to more than was charged. The car's counter is cumulative for its own charge session, and a Hub record that begins while the car is already charging appears to take the end counter without subtracting the counter at its first sample. One outcome: a charge the Hub starts recording mid-session reports the energy added during what it recorded (end counter minus the counter at its first sample, never negative); a charge that starts inside the window reports as today.
</task>

<scope>
Find where the Hub's charge record takes `charge_energy_added` (the collector's charge lifecycle and its close at hand-back; M03-T20 closes an open session at hand-back). Files: that code and its tests. Not under `src/storage/db/` or `src/import/` (another writer holds them now); if the fix lies there, stop and report `status: blocked` with file and line and the fix you would make. Imported TeslaMate charges are out of scope.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/CHARGE-SEGMENT-ENERGY-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. Never touch the Hub installed on this Mac or its data.
</instructions>

<acceptance>
New filter `charge_segment_energy_` (more than zero tests): a record that begins with the car's counter at 0.66 and ends at 9.56 reports 8.90; a charge that starts at 0 inside the window reports its end counter; a counter that resets mid-record (a new car session) is not negative and is counted per session; a record split by a window end and continued in the next window sums to the session's total. Still passing: the charge lifecycle filters you find (name them), `handback`, `live_delta_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md: where the value came from and the fix. End with the RESULT block, at most 6 lines.
</output>
