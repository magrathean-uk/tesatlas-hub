# Brief REV-CX-M09-T21 - review of `setup-fleet figures`, the verb the consent page trusts

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. The change is one commit, `7c5688bc` (368 lines: `src/runtime/fleet_figures.rs`, the verb's declaration and dispatch, `tests/cli_admission.rs`); review it as it stands at `37ee797a` (branch `task/M09-T19a-fleet-repair-service`, after the line took main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for. The Fleet sign-in route costs the owner money: Tesla bills each request. Before the first billed request the Mac app shows a consent page with the polling cadences, the prices and the monthly cap, and records the owner's acceptance of exactly those figures. The app no longer reads them from the configuration file; it asks the service with this verb, shows exactly its answer, and treats a consent record as valid only for an equal answer. The verb's contract: section 12 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`. The writer's brief and result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T21/start.md` and `result.md`.
- The writer states: the verb reads the configuration through the service's own loader, so every valid spelling of a setting gives the answer the running service uses; it opens no store, sends nothing and writes nothing, whether or not the service runs; refusals `config_unreadable`, `config_invalid`, `fleet_provider_not_selected`, `collector_cadence_invalid`.

## Task
Report every defect class once, with file and line and a concrete failure (state, event, wrong outcome). In particular:
1. Truth of the answer: for every figure in the answer (the collection interval, the six polling cadences, the two prices, the monthly cap), is it the value the running service acts on, by the same code path (defaults, overrides, clamps, unit conversions)? Find any configuration, valid for the service, for which the verb states a figure that differs from what the collector or the cost guard uses, or states a figure the service would refuse to run with. Check the price of a state check and of the vehicle list against what the cost guard counts.
2. Side effects: no store or key file opened, nothing created, no network, no change of state; safe while the service runs and while it does not.
3. The shape: exactly section 12, with no field that could be read as another (cents and dollars, seconds and milliseconds, null and zero). What does a reader that compares two answers for equality see when a default changes in a later version of the service?
4. Refusals: each named refusal is reachable and tested; a configuration the service's loader rejects is never answered with figures.
5. The tests: do they pin the defaults, every override spelling, a non-Fleet configuration and an unreadable one; would a wrong figure fail one of them?
6. Platform: the verb compiles and behaves the same on Linux.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- Correctness only, inside this scope; no style. This is the one review of this change; a repair gets one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 37ee797a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M09-T21

## RESULT REV-CX-M09-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M09-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
