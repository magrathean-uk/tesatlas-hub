# Brief INTEG-20261121 - integration of five repaired branches

Fresh branch from main d56471c0. Merge with git merge --no-ff (never rebase, squash or force), in this order: task/ISS-A3851-a3851, task/FIX-HANDOVER-TLS-tls, task/FIX-B6-b6, task/ISS-A1332-a1332, task/M03-T26-repair.
Schema rungs: main is at 82. If more than one branch adds a migration rung, keep merge order and renumber later ones to the next free rung, updating their tests and any version allow list (store_opening.rs) and import_seam_schema test expectations. Never drop a commit; no cargo fmt.
Then one lane entry with a short TMPDIR (for example /private/tmp/integ21; collector tests bind a socket whose path must stay under 104 bytes): cargo check --locked --all-targets; cargo clippy --locked --all-targets -- -D warnings; cargo test --locked --lib -- design_later_ storage::db:: shutdown fix_handover serving broken_drive_repair staged_seam physical. Fix compile or test failures (at most two loops). Waiting for this lane is allowed in this brief, up to 90 minutes; if no slot in that time return blocked: slot.
Do NOT start the whole suite. Notes: /Users/owner/dev/source/teslatlas-service/.plan/work/INTEG-20261121/notes.md. End with the RESULT block (head, merges, conflicts, renumbered rungs, results).
Rules otherwise: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INTEG-20261121

## RESULT INTEG-20261121
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261121/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261121/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label INTEG-20261121 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261121/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
