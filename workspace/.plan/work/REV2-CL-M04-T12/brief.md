# Brief REV2-CL-M04-T12 - yes or no on the repaired live-connection outage handling

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Frozen commit `9dcc7052` (branch `task/M04-T12-stream-outage`). This round covers the repair only: `git diff effaad3b..9dcc7052` (twelve commits, nine files under `src/collection/tesla_stream/` and `src/collection/collector/`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A GPT model (Codex) wrote it.
- The review of effaad3b by a Claude model: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M04-T12/findings.md` (B1, S1 to S4, three notes). What the repair was told to do, with the lead's rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M04-T12-repair.md` (six points) and `M04-T12-repair-finish.md` beside it (test files of the changed modules were put in scope). The writer's notes, which map every changed expectation of an older test to a ruling: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/notes.md`, receipt `evidence.md`. Claims to be checked, not trusted.
- Reported executing results at 9dcc7052: all-target check; 270 stream tests, 12 outage tests, 19 m04_t12 tests; Clippy with -D warnings; the repository gates. The whole suite has not run on it.

## Task
1. For each of B1 and S1 to S4: fixed or not at 9dcc7052, with path:line.
2. Look hardest at:
   - Busy (429, 503, Close 1013): its own slow schedule again, Retry-After honoured when present, and no path by which a Busy answer enters or restarts a fast schedule;
   - the two phases: fast retries for at most five minutes from the first failed attempt of an outage, then the old slow waits until a session delivers data. Count the attempts an hour in each phase. Can the fast phase be re-entered again and again without real recovery (for example a session that is accepted, delivers one sample and is refused again, as two listeners taking the stream from each other would produce), so that the bound does not hold in the case it was made for?
   - the targeted state check: at most one per car in sixty seconds whatever the stream does, never for a car held as asleep or offline; and that the limit cannot suppress a check the scheduler itself needs for another reason;
   - the quiet reconnect after a stable session's end: no outage, no targeted check and no early fallback read while the reconnect succeeds; and when that reconnect fails, the outage is reported from the right moment and polling takes over within one interval;
   - reasons at INFO: fixed vocabulary, `unrecognised_error` for anything unknown, the grammar-limited token only, counts per reason; nothing of the car's data or identity;
   - every older test whose expectation changed: is the change the consequence of one of the six rulings, or was a test loosened to make the repair pass?
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M04-T12/findings.md`.

Blocking means: collected data can be lost or doubled; a sleeping car can be woken; Tesla is contacted outside an open window or at a rate that risks the account; the collector can stop collecting. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for this repair. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 9dcc7052`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CL-M04-T12

## RESULT REV2-CL-M04-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M04-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M04-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CL-M04-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
