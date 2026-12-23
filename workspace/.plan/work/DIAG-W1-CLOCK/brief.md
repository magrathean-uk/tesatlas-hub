# DIAG-W1-CLOCK Why the Hub closed G's first window as clock_invalid

Task: DIAG-W1-CLOCK. Read-only diagnosis; change nothing in the Hub's state, its files or its service; commit nothing. Write only under /Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-W1-CLOCK.

Facts: the installed Hub (build 1c7aa56, `/Applications/Teslatlas Hub.app`, LaunchAgent `com.teslatlas.hub`, config `~/Library/Application Support/Teslatlas Hub/config.toml`, service pid 62041, never restarted, `runs = 1`) had window 1 (grant seq 2, 11:17:00 to 11:47:00 GMT, 14 November 2026) confirmed `phase` `open` at 11:17:20 GMT. At 11:29:10 GMT `window status` showed `phase` `closed`, `closeReason` `clock_invalid`, `trusted` true, `faulted` false. The Mac's clock is right (sntp offset +0.0005 s). A caffeinate hold (`-i -m -s`) has run since 10:39 GMT. Between about 10:20 and 10:30 GMT the owner's <private-tunnel> sitting changed this Mac's network and tunnel and stopped on a failure. Part 1 evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/result.md` and `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/`.

Find out, with evidence: (1) the exact moment and code path that closed the window `clock_invalid` (the Hub's own logs: find where the service writes them, unified log for its process, the window ledger or journal in the store via `sqlite3 -readonly` only; never `immutable=1`); (2) which clock reading tripped it (wall against monotonic drift, the process-relative monotonic origin in `src/collection/window/clock.rs` against `mono_boot_scoped`, a sleep the caffeinate hold did not prevent, `kern.boottime`, a tick gap); `pmset -g log` around 11:17 to 11:29 for sleep or dark wake; (3) whether a new window would close the same way, and what the owner or operator can do now without a code change (for example a fresh grant, or what to avoid); (4) the smallest product fix and the test that would show it. Read source in `/Users/owner/dev/source/teslatlas-service/hub` (local main 15031ed; the installed build is 1c7aa56, so check the relevant files did not change between them).

Rules: no `window` command that changes state (no issue, open, close, void, trust); `window status` and `status` only. Never print tokens, keys or process environments; never use pgrep -fl; never touch the Keychain or answer a dialog. No VPS access.

Finish with the RESULT block: `## RESULT DIAG-W1-CLOCK`, `status: done | partial`, `summary:` (first line: the cause in one plain sentence; then the moment, the reading, whether a new window would hit it, what can be done now, the fix), `changes:`, `verification:`, `risks:`, `questions_for_g:`. At most 30 lines. UK English, no em dashes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DIAG-W1-CLOCK

## RESULT DIAG-W1-CLOCK
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-W1-CLOCK/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-W1-CLOCK/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label DIAG-W1-CLOCK -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DIAG-W1-CLOCK

## RESULT DIAG-W1-CLOCK
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-W1-CLOCK/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DIAG-W1-CLOCK/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label DIAG-W1-CLOCK -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
