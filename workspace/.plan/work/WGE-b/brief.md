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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT WGE-b

## RESULT WGE-b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label WGE-b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
