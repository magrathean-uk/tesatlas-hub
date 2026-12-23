# M02-T07A Open G's first collection window now (part 1 of M02-T07)

Task: M02-T07A. Operator task on this Mac; no code, nothing committed. Write only under /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A and `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/` (mode 0700).

Authority: G typed in the lead chat at 10:25 GMT on 14 November 2026, "Yes, open it now", to the question "Is <other-project> done, so I can run the checks and open your first window now?" (DEC-110 two windows, DEC-111 read-only TeslaMate checks, DEC-129). G is at the Mac now.

Follow `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/runbook.md` exactly: section 0 (shell set-up), section 1 (all preconditions; P0, P1, P2, P4, P5, P8, P9 passed this morning, re-run them anyway, they are quick; P6, P7 and the two TeslaMate checks P10 and P11 are owed), section 2 (keep-awake hold), section 3 up to and including `window open` and the first `window status`. For P10 and P11 load and follow the `<private-server>` skill: only the two fixed read-only queries of the runbook, through the read-only route, nothing written on the <private-server>, the token value never leaves the database; never change <private-server> DNS, resolver, WireGuard or network configuration. Save their output as the runbook says (moment 1).

Times: START = the next whole minute at least 2 minutes after your last precondition passes; W1_END = START plus 30 minutes. Use the issuer key reference `<issuer-key-reference>` through `op-cached --path` only; never print, copy or log the key; 1Password may ask G once to approve, wait up to 5 minutes for it.

Stop rules: the first failed precondition stops you: change nothing, report it. A macOS or Keychain dialog is never answered and a process waiting on one is never killed (`/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/incident-2026-11-14.md`). Do not press anything in the Hub app; do not sign in; do not pair any App; no vehicle command. Never use pgrep -fl; never print process environments.

Done when `window status` shows `phase` `open` (or `pending` with START within 3 minutes) with `deadline` = W1_END; then finish at once (do not wait for the window) with the RESULT block: `## RESULT M02-T07A`, `status: done | blocked`, `summary:` (first line exactly `window: open from <START> to <W1_END> GMT` or the failed precondition; then each precondition pass or fail in one line; where the keep-awake hold runs and how it is stopped), `changes:` (evidence files), `verification:`, `risks:`, `questions_for_g:`. UK English, no em dashes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T07A

## RESULT M02-T07A
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T07A -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T07A

## RESULT M02-T07A
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T07A -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
