# Brief REV-CX-M04-T11 - the one review of the intake latency figure at ce94754f

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `ce94754f` (branch `task/M04-T11-intake-latency`). Review `git diff 1ac8196a..ce94754f` (one commit, six files: `src/collection/collector/tick.rs`, `owner_supervision.rs`, `streaming.rs`, `src/runtime/operator/authority.rs`, and two test files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for: the collection targets include "at most 250 ms p95 from an admitted observation to durable commit on the named host and storage, excluding upstream delivery time", and the Hub exposed no such figure. This change keeps the figure in memory for the current collection window and reports it in the operator's `window status` answer as `intakeLatency` (epoch, count, p50Ms, p95Ms, maxMs). Acceptance: the block M04-T11 in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`. The writer's notes on the two points it measures between: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/notes.md`; its result: `result.md` beside it. Claims to be checked, not trusted. A Claude model (Sonnet) wrote it.
- Reported executing results: 6 `intake_latency` tests, 699 collector and operator tests, Clippy with -D warnings and the layout gate pass.

## Task
1. Are the two points right for the target's words: does the start mark the moment an observation is admitted (not when it was requested from Tesla, and not after the commit began), and does the end mark a commit that is durable as the store defines it (not merely a returned call into a write queue)? Is upstream delivery time excluded?
2. Cost and safety on the write path: nothing but clock reads and a bounded in-memory record is added; no lock is held longer or taken in a new order; no durable write, no file, nothing on an empty poll; the record cannot grow without bound over a four-hour window, and what it does when the bound is reached is sound for a p95.
3. Correctness of the figures: the p50, p95 and maximum over the samples kept; duplicates, refused results and failed commits are not counted; the reset when a window's run starts and on restart cannot mix two windows.
4. Exposure: the operator answer gains only these numbers; no identifier, token or payload; the answer's existing consumers (the Mac app reads `window status`) are not broken by the new key.
5. The tests can fail for the faults they are named for.

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line and the concrete sequence. Blocking means: collected data can be lost, delayed or corrupted by the measurement; a lock or wait is added to the write path; or the figure reported is not the figure the target names. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: ce94754f`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M04-T11

## RESULT REV-CX-M04-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M04-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
