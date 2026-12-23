# Brief CC-2 - the session fee follows the stored row flag

<task>
New hub worktree from task/CC-1-cc1 (a8baf7d4: main 836529ed plus CC-1, the charge session ledger that sets every baseline and carries `continues_plug_in` on `ProjectionCharge`; the lead's lane passed check, clippy and lifecycle, handback, cost_tests and the 29 `charge_continuity_` cases; notes /Users/owner/dev/source/teslatlas-service/.plan/work/CC-1/notes.md). Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md, sections 2.5 and the CC-2 entry. One outcome: live close and retroactive fill waive the session fee exactly when the row's `continues_plug_in` is true; a row with `NULL` (written before this change) falls back to today's inference.
</task>

<scope>
Files: a migration adding the nullable column to the Hub charge table (the next schema rung; follow how rung 83 was added, including the admitted-version lists in `src/storage/db/store_opening.rs` and the upgrade tests, so a v83 store upgrades and the read-only and migration-candidate openers stay correct), the charge upsert in `src/storage/db/geofences_and_terrain.rs` (near 1271), close (near 1222) and fill (near 1342), `src/runtime/lifecycle/models.rs` (`charge_continues_plug_in_from` takes the flag first), storage tests. Pack bytes and the 1.4 physical row bytes stay unchanged. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/CC-2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Tests: C07 fee on live close and on fill (DC per-kWh tariff, £2 fee, both windows inside the fence: £2 in total), C01 and C17 (£2 in total), C06 and C13 (£4), an old row with `NULL` (inference unchanged), pack and 1.4 physical row bytes unchanged, a v83 store upgrades to the new rung with its rows intact. Still passing: `charge_continuity_`, `lifecycle`, `cost_tests`, `geofence`, `migration`, `store_opening`, `upgrade_start_checks`, `setup_marker`, `handback`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CC-2/notes.md: the rung, the upgrade path, the fee rule. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CC-2

## RESULT CC-2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label CC-2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CC-2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
