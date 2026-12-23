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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT WGE-a

## RESULT WGE-a
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-a/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-a/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label WGE-a -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/WGE-a/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
