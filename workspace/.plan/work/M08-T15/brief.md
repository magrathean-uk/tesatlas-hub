# Brief M08-T15 - last pass of the Hub Clippy clean-up (continue on the existing branch)

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Your Hub worktree: `/Volumes/4TB/dev/worktrees/hub/M08-T15`, branch `task/M08-T15-clippy-clean`, head 39a3b45. Continue there. Never edit the Hub main checkout.
- Hub main has moved (it gained the credential fence fix and the app pre-beta batch). First `git rebase main` in your worktree and resolve any conflict by keeping main's code and re-applying your lint fix (the `Cargo.toml` hunk may conflict).
- The files that were off limits are free now. The three remaining errors you reported are yours to fix: `src/auth/credential_sign_in/discovery_tests.rs:119` and `src/collection/window/tests/import_seam_coverage.rs:38,45`. The rebase may surface new lint errors in the newly merged code; fix those too. Only `src/platform/name_migration/**` (if present) stays off limits.

## Task
1. Loop until `cargo clippy --locked --all-targets -- -D warnings` exits 0: mechanical fixes only, no behaviour change, no `#[allow]` unless the lint is wrong for the code (one-line reason). Each run goes through the host slot and you WAIT for it however long: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M08-T15 -- /bin/bash -c 'cd /Volumes/4TB/dev/worktrees/hub/M08-T15 && nice -n 12 cargo clippy --locked --all-targets -j 3 -- -D warnings'`.
2. Then once, through the slot: `nice -n 12 cargo check --locked --tests -j 3 && nice -n 12 cargo test --locked --lib -j 3 -- --test-threads 3 backup_ credential_sign_in import_seam` (the test name filters cover the files touched).
3. Commit with explicit pathspecs (`style(lint): ...`). Never amend, push, merge or tag. `git status --porcelain` empty at the end.

## Constraints
- No Keychain access of any kind (never run `security`). No network. No new dependencies.
- Write nothing under any `.plan/` except `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T15/`.

## Done when
- Clippy exits 0 at the rebased branch head, the check and the test run pass, and the RESULT gives the head sha, files changed and test counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T15

## RESULT M08-T15
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T15/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T15/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T15 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
