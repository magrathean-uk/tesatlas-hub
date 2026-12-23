# Brief CHARGE-SEGMENT-ENERGY round 2 - subtract only what an earlier record of the same session counted

<task>
Same worktree and branch (task/CHARGE-SEGMENT-ENERGY-cse, head 05d5c753; notes /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md). The Codex review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-CSE/findings.md (read it whole). Round 1 sets the baseline to the first sample's counter after any hand-back, which loses energy for a new plug-in that starts after a window opens (P2-1), conflates a known zero with an unknown baseline across a restart (P2-2), drops the session fee of a new plug-in (P2-3), and still leaves the whole counter where no hand-back event exists (P2-4).
Lead ruling (change of approach): the car's counter is the true energy of its session. A record subtracts only what an earlier Hub record of the same session already accounted for, and only with evidence that it is the same session: the previous window's retained state ended with this car charging, the counter at the new record's first sample is not lower than that state's accounted amount, and no reset was seen. Then the baseline is the amount the earlier record accounted for (exact conservation: the rows sum to the car's session counter). Without that evidence the baseline is zero (the whole counter belongs to this record) and billing treats it as a new plug-in (its session fee applies). An unknown opening counter stays unknown, never zero. Also find out why G's window 22 record (after the 19:56 install between windows 21 and 22) took the whole counter although window 21 had recorded the start of the same session: if the retained state did not survive the install, make it survive a restart or an upgrade, or record why it cannot.
</task>

<scope>
Files: `src/runtime/lifecycle/` (the files round 1 changed and `state_and_updates.rs`), and `src/storage/db/collection_coverage.rs` for the hand-back event of an idle vehicle (P2-4) if the fix needs it (no other writer holds it now). If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/CHARGE-SEGMENT-ENERGY-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. Never touch the Hub installed on this Mac or its data.
</instructions>

<acceptance>
`charge_segment_energy_` covers each review case: a new plug-in after a window opens (first poll 0.66, end 9.56) records 9.56 and keeps its session fee; a session split across a window end, with and without a restart between, sums exactly to the session counter (including the reviewer's 0.00, 0.64/0.63 dip and 0.64/0.66 cases); an unknown opening counter is not treated as zero; an idle vehicle that plugs in between windows records the whole counter once; a reset inside a record still splits by car session. Still passing: `lifecycle`, `handback`, `live_delta_`, `geofence`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md: the rule, the evidence used, why window 22 lost continuity. End with the RESULT block, at most 8 lines.
</output>
