# Brief REV-CX-M09-T11 - the one review of the revived Fleet tests and the scope witness at 2a745183

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `2a745183` (branch `task/M09-T11-fleet-tests`, cut from the Fleet line `task/M09-T19a-fleet-repair-service` at c3a93d47; Fleet is not on main). Review `git diff c3a93d47..2a745183`. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- What it is for: 102 Fleet tests had been parked with an ignore while Fleet was parked. With the Hub's own Fleet grant admitted, they are revived: fixtures now seed Fleet rows through the own-grant path; tests that need vehicle commands or push telemetry stay ignored with a reason that names the ruling (no vehicle command, no telemetry push); and the doctor's `fleetCollectionScopes` check now reads a recorded scope witness instead of failing on every Fleet Hub. Acceptance: the block "### M09-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writer's lists (every test revived, rewritten or still ignored) and evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T11/notes.md`, `evidence.md`, result `result.md`. The contract of the Fleet verbs and states: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`. Claims to be checked, not trusted.
- Reported executing results at 2a745183: 239 fleet tests (3 ignored), 29 diagnostics, 7 readiness, 62 launch agent, 10 readiness command-line tests, 752 collector tests on an earlier commit of the branch, Clippy with -D warnings, the repository gates.

## Task
1. The product code that changed (`src/runtime/diagnostics.rs` and anything else outside tests and fixtures): what does the doctor now accept as proof of the collection scopes, where is that witness written and by whom, and can the doctor now pass for a Fleet login whose token does not carry the scopes (a narrowed refresh, a row written another way, an older row)? The writer names the narrowed-refresh case as a risk: say what catches it and when.
2. The fixtures: do they reach the store only through the own-grant path a production sign-in uses, and is any fixture or helper reachable from a production build (missing `cfg(test)` or feature gate)?
3. The two rewritten tests (`schema_55_cursor_encrypted_fleet_row_stays_refused_unread`, `fleet_preflight_rejects_a_pair_without_the_recorded_scope_witness`): does each still pin the safety property its predecessor pinned, or was a property dropped?
4. The five tests still ignored: is each one really blocked by "no vehicle command" or "no telemetry push", and not by something that should work now?
5. A sample of the revived tests (at least ten, across files): were assertions weakened to make them pass (a looser match, a removed check, an `is_ok` where a value was compared)?

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line. Blocking means: the doctor or the admission can now report a Fleet login as usable when it is not; a fixture path is reachable in production; a revived or rewritten test no longer pins the safety property it was written for. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 2a745183`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M09-T11

## RESULT REV-CX-M09-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M09-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
