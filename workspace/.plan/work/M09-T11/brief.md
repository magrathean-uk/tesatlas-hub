# M09-T11 (repair) - the revived Fleet tests and the scope witness after their one review

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T11). Your worktree: `/Volumes/4TB/dev/worktrees/hub/M09-T11`, branch task/M09-T11-fleet-tests, head 2a745183. The review of that commit by the other vendor: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T11/findings.md` with `evidence.md` beside it (verdict changes-required: B1, B2, B3, S1). This is the one repair round; the reviewer then gives one yes or no. The lead's rulings, each its own commit with its tests:

1. B1. The stored own-grant pair must itself be the proof of the collection scopes, at every moment. So a refresh is held to the same scope check as the first grant: a refreshed token that lacks the collection scopes is not stored as a usable login; the login goes to the state that asks the owner to sign in again, exactly as a refused grant leaves it (the Fleet repair's scope check before the replacing commit, review point B6 of the Fleet line, is the model). With that, the doctor's check on the origin is true by construction; say so where it reads it. Tests: a narrowed refresh is refused before the commit and the earlier pair is handled as the existing refusal path handles it; the doctor and the admission report sign-in required afterwards. If the refresh path already makes this check, show it with path:line and change only the doctor's wording and tests.
2. B2. The fixture writer is compiled only for tests: `cfg(test)` or the crate's existing test-doubles feature, never `debug_assertions`. Show with `git grep` that no build without that feature can reach it.
3. B3. Bring back the coverage that was lost: tests in which a pair without the collection scopes is refused by the preflight, the admission and the doctor, beside the tests for older rows.
4. S1. The ignored Fleet fence test that already expects the command refusal runs again.

Limits as in your start note, with one widening for point 1: you may change the refresh path of the Fleet credentials where the scope check belongs, and nothing else in product code. Verify in one lane entry: `cargo test --locked --lib fleet`; the diagnostics, readiness and launch agent tests by name; the refresh tests by name; Clippy with -D warnings; the layout, provenance and strict name-policy gates.

Done when: the four points hold at your final commit and the RESULT names it and the test for each point.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T11

## RESULT M09-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
