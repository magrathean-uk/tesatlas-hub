# Brief WGE-b round 2 - pause new grants during the probe, keep held permits

<task>
Same worktree and branch (task/WGE-b-wgb, head f6bf6089; notes /Users/owner/dev/source/teslatlas-service/.plan/work/WGE-b/notes.md). Round 1 holds the gate during an in-grace probe by cutting held request and stream permits, so during a drive past the signed end the stream reconnects at every probe (every 300 s, 30 s while retrying) and loses frames, which is what drive grace exists to avoid. Lead ruling: widen the scope to `src/collection/window/gate.rs` for a pause that grants no new permit while the probe runs and leaves held permits running; the probe's answer then keeps the grace (driving) or closes the window as today. One outcome: during an in-grace probe no new permit is granted, held permits are not cut, and the two round-1 edge tests still pass.
</task>

<scope>
Files: `src/collection/window/gate.rs`, `src/collection/window/controller.rs` and the window tests. Keep every gate function that `src/api/fleet_api/egress.rs` calls at its current signature (another branch changes egress.rs). Take the 5 s probe bound from the one constant in `src/runtime/operator/authority.rs` if it is reachable without editing authority.rs; otherwise leave the controller constant and note it. If the outcome needs another file, stop and report `status: blocked` with file and line. Normal windows (no grace field) behave exactly as today.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/WGE-b-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
A new `window_grace_edge_` test: a stream permit held when an in-grace probe starts keeps running through the probe and a new permit request waits until the probe answers; WGE-a's four and round 1's two tests still pass. `drive_grace`, `collection::window`, `handback` and `window_gate` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/WGE-b/notes.md. End with the RESULT block, at most 6 lines.
</output>
