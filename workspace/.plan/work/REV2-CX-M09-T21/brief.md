# Brief REV2-CX-M09-T21 - the one yes or no after the repair of `setup-fleet figures`

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `69c83078` (branch `task/M09-T21-fleet-figures`). The repair is `37ee797a..69c83078` (commits 357974df, aa9dcfdf, 69c83078). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/findings.md` (reviewed 37ee797a; changes required: R1 to R4). The lead's rulings, four points: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T21/repair.md`. The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T21/repair-notes.md`; its result: `result.md` in the same folder. The contract: section 12 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`.
- The writer states: R1, any Fleet polling interval above the scheduler's limit of 100 years (3,153,600,000 seconds) is refused by the shared cadence check, and the scheduler and that check read the limit from one constant; R2, the binary answers the verb before the development journal or logging starts; R3, the loader's warnings are collected and dropped for this verb only; R4, this verb prints the bare `<code>: <text>` line, as sections 1, 11 and 12 say; the other `setup-fleet` verbs still print the binary's name first and were left alone (outside the brief), and the app's reader cannot parse that form.
- The writer names two side effects of R1: the limit applies in every mode, so a configuration of another provider with an unused Fleet polling value above the limit is now refused by the cadence check; and "refused by the loader" means that shared check, while the file itself still loads.
- Reported executing results at 69c83078, umask 022: `cargo check --locked --all-targets`; library tests `fleet_figures` 10, `config` 116, `scheduler` 9, `production_start_admission` 3; `--test cli_admission` 19; Clippy with -D warnings; the Linux compile check; the four gates.

## Task
Answer yes or no: is the verb now safe for the consent page to rest on? Check in particular:
1. R1: for every interval the verb can state, does the scheduler now construct a deadline equal to the stated figure, on macOS and Linux? Is the bound one constant used by both sides, and does the new test build the real deadline? Is refusing an unused Fleet value in another provider's configuration a regression for any existing valid configuration that matters (say which, with the default values)?
2. R2: on every path of the verb, is nothing created or changed, with the development variables set and with an unusable journal folder? Did moving the verb ahead of the journal skip any check that the other verbs rely on (configuration ownership and mode, the refusal of an unsafe file)?
3. R3 and R4: standard error empty on success and exactly one contracted line on each of the four refusals; other verbs' output unchanged.
4. Anything of your first review left open, and anything the repair broke elsewhere (the moved fallback constant in `authentication.rs` and `scheduler.rs`: same value, same uses).

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T21/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 69c83078`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M09-T21

## RESULT REV2-CX-M09-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M09-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
