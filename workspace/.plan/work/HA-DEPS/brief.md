# Brief HA-DEPS - clear the open Dependabot alerts in the parked Home Assistant package

<task>
New hub worktree from main (8500da45). GitHub reports open alerts in home-assistant/uv.lock: aiohttp (8 alerts, fixed in 3.14.4) and Pillow (2 alerts, fixed in 13.0.0). Move both to a fixed version with the smallest lockfile change (`uv lock --upgrade-package aiohttp --upgrade-package pillow`, keeping pyproject constraints unless one blocks the fix; then widen only that constraint). The package is parked but must keep working.
</task>

<scope>
Files: home-assistant/uv.lock, and home-assistant/pyproject.toml only if a constraint blocks a fixed version. Nothing outside home-assistant/. The retired viewer/ and the Go bridge are out of scope.
</scope>

<instructions>
Read home-assistant/AGENTS.md for its checks. Fetching packages from PyPI is allowed. Run everything with `nice -n 15`; no Rust builds. Unset inherited GIT_* variables. No subagents. Never push, merge or switch branches; commit with pathspecs and name the old and new versions in the body.
</instructions>

<acceptance>
`uv run --locked pytest tests/test_config_flow.py tests/test_coordinator.py tests/test_diagnostics.py`, `uv run --locked --no-default-groups --group floor pytest` and `uv run --locked ruff check .` pass in home-assistant/; the lock resolves aiohttp >= 3.14.4 and Pillow >= 13.0.0; `git status --porcelain` is empty.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/HA-DEPS/notes.md. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT HA-DEPS

## RESULT HA-DEPS
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HA-DEPS/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HA-DEPS/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label HA-DEPS -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HA-DEPS/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
