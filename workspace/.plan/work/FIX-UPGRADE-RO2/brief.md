# Brief FIX-UPGRADE-RO2 - the app's Start preflight answers on the previous schema

<task>
New branch task/FIX-UPGRADE-RO2-ro2 from task/FIX-UPGRADE-RO-ro (6e81ab76, which makes the start-up set-up checks admit any supported older schema). Remaining defect, seen on G's Hub (schema 82) with the 6e81ab76 build: the `preflight` verb (the Mac app's Start, src/platform/start_preflight.rs:100) answers "Hub data is unavailable: unsupported hub schema version 82", because it opens with `HubStore::open_read_only`, whose admitted set (src/storage/db/store_opening.rs, the check after `admit_store_version`) is the head, 78, 79 and 80 only; `hub_is_never_configured` (src/platform/macos_launch_agent.rs:109) has the same open. After an app update with the service stopped, Start refuses until something migrates the store. Outcome: on a set-up Hub at the previous heads, `preflight` answers as it does at the head.
</task>

<instructions>
1. The comment above that check says a store below the head lacks only parts no read-only route reads, but the code admits only listed versions. From the migrations, state in notes what rungs 81, 82 and 83 add. If no read-only route reads them (preflight, readiness check, configured and published vehicles, credential status and selected-credential decision, the status and diagnosis lanes), admit 81 and 82 in the general read-only set and correct the comment. If some route does read them, leave the general set and open with the migration-candidate opener only in `start_preflight` and `hub_is_never_configured`, after showing each of their reads is valid at 81 and 82.
2. Tests: a set-up v82 store and a v81 store, each with a marker and a configured vehicle, give the same `start_preflight` answer as the head store would (not an unsupported-schema refusal); a newer schema, a wrong application id and a v77 store still refuse. The v82 case must fail on 6e81ab76.
3. If the fix needs files beyond store_opening.rs, start_preflight.rs, macos_launch_agent.rs and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/r2$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, store_opening, migration, upgrade_start_checks, start_preflight and service_cli (each more than zero tests, all pass; if a filter matches none, name the filter that covers that code instead). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md with the rung findings and the new tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-UPGRADE-RO2

## RESULT FIX-UPGRADE-RO2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label FIX-UPGRADE-RO2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
