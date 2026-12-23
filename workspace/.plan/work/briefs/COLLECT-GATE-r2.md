# Brief COLLECT-GATE round 2 - the loop's tails stop waiting on the gate too

<task>
Same worktree and branch (task/COLLECT-GATE-cg, head 20c9b95b; notes /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md). The Codex review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/findings.md (read it whole). Lead ruling, two items in this round, each with a test that fails on 20c9b95b and passes after:
1. P1: export replay (src/collection/collector/owner_supervision.rs:978, 991, 1856) and the Fleet loop (src/collection/collector/fleet_supervision.rs:253) no longer wait for the publication gate when it is busy: they check whether the outbox has work first, and when the gate is held they defer the replay to a later iteration, so the next poll of an asleep or offline car is not held behind a hand-back. Test through the loop (not the tick helper alone).
2. P2 (deferred first snapshot stranded after a restart, tick.rs:1298, 1382, 1394; owner_supervision.rs:1970): a deferred first snapshot of a car with no v2 base is recovered after a restart from the durable outbox, also when the car is no longer listed; or, if that cannot be made safe in these files, the first snapshot of a car with no v2 base is never deferred (it waits for the gate as before) and the notes say so.
The other P2 (the hand-back reads stored rows in separate statements, so a concurrent tick can hand it a sample without its charge) is not this round: the lead pairs COLLECT-GATE with PG-2 (consistent reads in the hand-back, design /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md) and they land together.
</task>

<scope>
Files: `src/collection/collector/owner_supervision.rs`, `src/collection/collector/fleet_supervision.rs`, `src/collection/collector/tick.rs` and the collector tests. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/COLLECT-GATE-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Two new `collect_gate_` tests for the two items; the round-1 five still pass; `c9_`, `live_delta_`, `handback`, `tick`, `intake_latency`, `p3bf2` and the Fleet supervision filter you find (name it) pass. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md. End with the RESULT block, at most 6 lines.
</output>
