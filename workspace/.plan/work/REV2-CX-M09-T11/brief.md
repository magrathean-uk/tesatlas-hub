# Brief REV2-CX-M09-T11 - the one yes or no after the repair of the revived Fleet tests and the scope witness

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `1c22543a` (branch `task/M09-T11-fleet-tests`, on the Fleet line, not on main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your first review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/findings.md` with `evidence.md` (reviewed 2a745183; changes required: B1, B2, B3, S1). The lead's rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T11/repair.md`. The repair is `git diff 2a745183..1c22543a` (six commits, 14 files): fbad464a B1 (a refreshed Fleet pair is held to the grant's scope check before its commit), 8a8ac463 B2 (the own-grant fixture writer compiled only in test builds), 298d32c7 B3 (the lost refusals by the preflight, the admission and the doctor), af0621ea S1 (the ignored fence test runs again), and two test adjustments.
- The writer states three things it left: the public `SignInAttempt::redeem` (`src/auth/credential_sign_in/protocol.rs:366`) can still store a Fleet grant without the scope check, and nothing in the product calls it; the older fixtures `seed_own_fleet_grant` and `seed_migration_for_test` of the binary are still compiled under `debug_assertions` only; after a narrowed refresh the provider preflight still admits the stop that asks the owner to sign in again, as the service contract says for an unresolved refresh.
- Reported executing results at 1c22543a: lib tests `fleet` 245 passed and 2 ignored, the diagnostics, readiness and launch agent tests, 46 named collector refresh tests, the readiness tests of the binary, Clippy with -D warnings, the repository gates.

## Task
Judge only the repair against the first review and the rulings. Answer yes or no.
1. B1: is a refreshed Fleet token that lacks the collection scopes refused before anything of it is stored, on every refresh path (the collector's, a manual one, a retry after an unknown outcome)? Does the login then stand in the state that asks the owner to sign in again, without losing the earlier pair's fence or leaving a usable login without the scopes? Is the doctor's scope witness now true by construction? Can the two new tests fail for their faults?
2. B2: is the own-grant fixture writer unreachable in any build that is not a test build? Are the two older fixtures the writer names the same defect class in a build that could be shipped (a release build has `debug_assertions` off; say what a debug build of the service can do with them and whether any shipped artefact is built that way)?
3. B3 and S1: are the refusals by the preflight, the admission and the doctor covered again for a pair without the collection scopes, and does the fence test run and expect the command refusal?
4. The public `SignInAttempt::redeem`: is it reachable from any production path or public interface of the service? If it is dead, say so; if it can be reached, it is blocking.
5. Did the repair change product behaviour outside the refresh path's scope check?

Blocking means: a ruling is not met; a login without the collection scopes can be stored or stay usable; a fixture writer or an unchecked redeem is reachable in a build that ships. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T11/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1c22543a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M09-T11

## RESULT REV2-CX-M09-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M09-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
