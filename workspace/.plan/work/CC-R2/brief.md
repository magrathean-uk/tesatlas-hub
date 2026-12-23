# Brief CC-R2 - fix the ST86 regression in the CC repair round

<task>
New hub worktree from task/CC-FIX-ccfix (1576c83b). The night lane on that head: every rev_cx_cc test passes, but `runtime::lifecycle::charge_tests::st86_an_old_blob_with_a_pending_seed_records_the_charge_it_proves` fails at src/runtime/lifecycle/charge_tests.rs:1266 (energies left [Some(25.0)], right [Some(20.0)]): an old saved state with a pending gained-range seed (first_energy_added 5.0) must still use the seed's 5.0 as the baseline, as on the base task/CC-3-cc3 (53e4dff9). Find which CC-FIX change broke it (likely P2-5 or P2-6; notes /Users/owner/dev/source/teslatlas-service/.plan/work/CC-FIX/notes.md) and fix the code so ST86 and every rev_cx_cc_ test pass. ST86 pins agreed behaviour: do not change that test.
</task>

<scope>
Files: the CC-FIX files in src/runtime/lifecycle/ and their tests. Anything else: stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rules 17, 19 to 22). No subagents, lean reads. Build and test only in the lane shape of rule 2 with /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Each lane check as `run-job --timeout 3600 /Volumes/4TB/dev/work/jobs/tesatlas/CC-R2-check-N -- <lane command>` with an `expect` file, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 3700 <folder>`; after one timeout commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
Passing: `cargo test --locked --lib -- rev_cx_cc charge_continuity_ cc2_ lifecycle cost_tests geofence migration store_opening upgrade_start_checks handback coverage` (includes st86). `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CC-R2/notes.md. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CC-R2

## RESULT CC-R2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-R2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-R2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label CC-R2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-R2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
