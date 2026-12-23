# Brief REV-CX-ASTRA-B1-FIX - yes or no on the repair of pull request 25's catalogue path admission

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `59a91c69` (branch `task/ASTRA-B1-FIX-binary-tests`), three commits over `3d3ae142`: `43b16966` (production: `src/storage/db/store_opening.rs`), `2bfa936e` and `59a91c69` (tests). Read with `git show`, `git diff 3d3ae142..59a91c69` and `git grep`; do not check out or switch branches.
- Background. Pull request 25 of the outside review (merged on this branch as 5a57d082, with the intake change dc084b6f) admits the catalogue paths before every connection open. In the night's whole suite two tests of the service binary then failed: `tests::doctor_does_not_create_or_initialize_a_missing_data_directory` (the error no longer contained "cannot inspect hub catalogue") and `tests::immutable_diagnostic_waits_for_a_transient_wal` (`UnsafeSharedSqlite` for the WAL file). The lead's brief for the repair: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/start.md`; the writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/notes.md`; its result: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/result.md`.
- The writer states: admission now leaves a missing data folder or catalogue to each opener's own earlier error and nothing is created for it; unsafe paths that exist are still refused first; the WAL test's witness file gets the catalogue's mode 0600, as SQLite would give it; a new test refuses a WAL with an unsafe mode without a wait; the check and the open are separate calls, a gap that pull request 25 already had.
- Reported executing results at 59a91c69 with umask 022: `cargo check --locked --all-targets`; the whole binary target 170 passed; `--lib storage::` 728 passed; `catalogue_path_admission` 3 passed; Clippy with -D warnings; the four repository gates.

## Task
Answer yes or no: is this repair safe to land with pull request 25? Check in particular:
1. For every path class that pull request 25 refuses when the path exists (owner, mode, type, symbolic links, a shared or unsafe SQLite side file), does the repaired admission still refuse it before any connection is opened, on every opener that pull request 25 covered? Name any opener that lost the check.
2. The missing case. For a data folder, a catalogue or a side file that does not exist at admission: does any opener create, follow or open something at that path afterwards without a check of what then is there? Compare three states: before pull request 25 (main `7a6e17b5`), pull request 25 as merged (`3d3ae142`), and the repair. Does the repair give an attacker with write access to a parent folder anything that `3d3ae142` refused and that main before the pull request also refused? Say plainly if the repair only returns the missing case to main's earlier behaviour.
3. `doctor` and the other read-only verbs: do they still create or initialise nothing for a missing data folder?
4. The tests: is mode 0600 for the transient WAL witness what SQLite gives a WAL beside a 0600 catalogue; does the new unsafe-mode test fail if the refusal is removed; do the two repaired tests still prove what their names say?
5. Scope: nothing else of pull request 25 changed.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-FIX/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this repair.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 59a91c69`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-ASTRA-B1-FIX

## RESULT REV-CX-ASTRA-B1-FIX
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-FIX/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-FIX/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-ASTRA-B1-FIX -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
