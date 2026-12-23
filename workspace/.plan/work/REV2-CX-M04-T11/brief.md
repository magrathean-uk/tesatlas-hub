# Brief REV2-CX-M04-T11 - yes or no on the repaired intake latency figure at 95d63230

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `95d63230` (branch `task/M04-T11-intake-latency`). This round covers the repair: `git diff ce94754f..95d63230` (two commits, eight files), read against the whole change `git diff 1ac8196a..95d63230` where you need it. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of ce94754f: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T11/findings.md` (B1 to B6, S1 to S3). What the repair was told: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/repair.md`. The rule that decides the design: measuring must never make collecting wait; a sample that cannot be recorded at once is dropped and counted as dropped. The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T11/result.md`. Claims to be checked, not trusted. An Opus writer made the repair.
- Reported executing results at 95d63230: 7 `intake_latency` tests; 699 collector and operator tests with one timing test that timed out on a loaded host and passed alone; Clippy with -D warnings; the repository gates.

## Task
1. For each of B1 to B6 and S1 to S3: fixed or not at 95d63230, with path:line.
2. Look hardest at: whether anything on either collection path can still wait for a reader, a logger or another collector because of the measurement (locks, channels, allocation under a lock, tracing); where the live connection's start time is taken and that it travels with the frame to the commit; that the end is taken immediately after the durable commit returns; that only observations this transaction inserted are counted, including the discovery reads; that the record is tied to the window's own identity, starts when the window opens, survives a collector retry, and can never be shown beside another window; what happens to samples at the dropped-sample path and that the count is reported.
3. The risk the writer names (an open refused at the same moment a retry starts loses that retry's samples): is that the only case, and is it harmless as described?
4. Name a new defect only where the repair itself introduces one.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T11/findings.md`.

Blocking means: collected data can be lost, delayed or corrupted by the measurement; a lock or wait is added to the write path; or the figure reported is not the figure the target names. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 95d63230`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M04-T11

## RESULT REV2-CX-M04-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M04-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
