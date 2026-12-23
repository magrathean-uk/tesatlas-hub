# Brief INTEG-20261120 - integration for tonight's install

Fresh branch from main cc799372. Merge with git merge --no-ff (never rebase, squash or force), in this order:
task/FIX-STREAM-COLUMNS-stream (0871b95e, reviewed, approved), task/FIX-SUSPEND-FALLBACK-suspend (77066b55, tests not yet rerun), task/FIX-B4-b4 (87650a9a), task/ISS-B100-b100 (reviewed, approved), task/FIX-APP-LAYOUT-layout (1dcc1020, tests only).
Resolve conflicts keeping both sides' intent; never drop a commit; no cargo fmt.
Then one lane entry (scripts/dev/day-lane.sh; use a short TMPDIR such as /private/tmp/integ20 for this entry, because collector tests bind a control socket whose path must stay under 104 bytes): cargo check --locked --all-targets; cargo clippy --locked --all-targets -- -D warnings; cargo test --locked --lib -- tesla_stream collector_resilience suspend astra_p06 collection::collector:: noop updates_delivery. Fix what fails (at most two loops). Waiting for this lane is allowed in this brief (it is the integration), up to 90 minutes.
Do NOT start the whole suite; the lead does. Notes: /Users/owner/dev/source/teslatlas-service/.plan/work/INTEG-20261120/notes.md. End with the RESULT block: head commit, merges, conflicts, results.
Rules otherwise: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INTEG-20261120

## RESULT INTEG-20261120
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261120/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INTEG-20261120/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label INTEG-20261120 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
