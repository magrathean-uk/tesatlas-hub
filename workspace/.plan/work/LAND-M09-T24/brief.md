# Brief LAND-M09-T24 - bring the accepted Fleet refusal lines up to main

<task>
The branch you start on carries M09-T24 (Fleet refusal lines: `report_fleet_outcome`, `load_fleet_config`, `CONFIG_RENAME_FAILED`, the CLI tests and the App fixture `fleet-refusal-lines.json`). It was reviewed and accepted on 18 Nov 2026 but never reached `main`. Outcome: this branch contains current `main` (8c673064) and still compiles and passes its own tests, so the lead can fast-forward `main` to it.
</task>

<scope>
Owned: this worktree and its branch only. Run `git merge main` (a merge commit; never rebase, squash, push or touch `main`). The only content conflict is `src/application/main/fleet_cli_tests.rs`: keep both sides' tests. If main changed a helper or signature the T24 code uses, adapt the T24 side with the smallest edit. No behaviour change beyond that, no new features, no subagents.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rules 13 and 14: never wait for a host slot in your session).
1. Merge, resolve, commit the merge.
2. Run the four repository gates from rule 11 (plain python, no lane needed). Fix what they report in files this branch touches.
3. One lane entry, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/LAND-M09-T24-check -- <lane command>` then `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <that folder>`: `cargo check --locked --all-targets`, then `cargo test --locked fleet_cli` and `cargo test --locked --test cli_admission setup_fleet` (each must run more than zero tests). Repair in-scope failures once and re-run once.
4. If the entry got no slot or timed out, do not wait again: commit and report `status: done-unverified` with the commands not run.
Do not run App (Swift) tests; the lead runs `FleetSignInFlowTests` at integration.
</instructions>

<output>
Append what you changed and the test counts to /Users/owner/dev/source/teslatlas-service/.plan/work/LAND-M09-T24/notes.md. End with the RESULT block (status, summary, changes, verification, risks), at most 10 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT LAND-M09-T24

## RESULT LAND-M09-T24
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/LAND-M09-T24/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/LAND-M09-T24/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label LAND-M09-T24 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/LAND-M09-T24/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
