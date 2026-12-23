# Brief FIX-UPGRADE-RO2b - finish the older-schema Start preflight

<task>
New hub worktree from task/FIX-UPGRADE-RO2-ro2 (eb7d7e4c, on main 6e81ab76). That branch makes the app's Start preflight (`src/platform/start_preflight.rs`) and the never-configured check (`src/platform/macos_launch_agent.rs`) open the catalogue as a migration candidate, so a set-up Hub at schema 81 or 82 answers as it would at the head; the earlier brief is /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/FIX-UPGRADE-RO2.md and its notes are /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md. Its one lane entry had one failure, `migration_final_snapshot_after_initial_base_is_servable`, which passed in the full suite of 6e81ab76. One outcome: the branch meets the earlier brief's acceptance, with that test explained: either RO2 causes it and you fix it, or it fails on 6e81ab76 too (run it there by exact name, five times each head) and you record the evidence.
</task>

<scope>
Files: as the earlier brief (store_opening.rs, start_preflight.rs, macos_launch_agent.rs and their tests). If the test's cause lies elsewhere, stop and report `status: blocked` with file and line and the evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR (`export TMPDIR=/private/tmp/r2b$$; mkdir -p "$TMPDIR"` inside the lane command). Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO2b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). For the 6e81ab76 runs use a detached `git worktree add` under /Volumes/4TB/dev/worktrees/hub/RO2b-base and remove it afterwards. Never push, merge or switch branches.
</instructions>

<acceptance>
As the earlier brief: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, store_opening, migration, upgrade_start_checks, start_preflight and service_cli (each more than zero tests, all pass), four repository gates; plus the five-and-five runs of the named test. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO2/notes.md: the cause and the evidence. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-UPGRADE-RO2b

## RESULT FIX-UPGRADE-RO2b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label FIX-UPGRADE-RO2b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO2b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
