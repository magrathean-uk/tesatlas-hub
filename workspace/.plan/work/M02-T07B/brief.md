# M02-T07B After G's sign-in: checks, then window 2 (part 2 of M02-T07)

Task: M02-T07B. Operator task on this Mac; no code, nothing committed. Write only under /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07B and `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/` (mode 0700).

Authority: G's "Yes, open it now" (10:25 GMT, 14 November 2026) for window 1 (11:17 to 11:47 GMT, open), and DEC-110 for window 2 (60 minutes, starting six hours after his sign-in, same day, he need not be there). G has just signed in through the app. Part 1 is `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07A/result.md`.

Follow `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/runbook.md` (corrected today: host-id through `jq -r .hostId`, `sudo -n docker exec` for the TeslaMate queries, the keep-awake hold detached; the hold from part 1 already runs until about 19:09 GMT in `$EV/keepawake-2`: check it, do not start a second one): section 3 "Operator, after the app shows Teslatlas Hub is ready" (save w1-status-signed-in.json; pass lines as written), the TeslaMate check for this moment (section 6, only the two fixed read-only queries through the `<private-server>` skill), then section 4 (compute window 2's start from the real sign-in time) and section 5 up to and including issuing and opening window 2's grant so that it opens by itself at its start (phase pending). Do not wait for window 1 to close or for window 2 to start: finish as soon as window 2 is pending.

Stop rules: a failed pass line stops you: change nothing more, report it. Use the issuer key reference `<issuer-key-reference>` through `op-cached --path` only; never print, copy or log the key or any token. A macOS or Keychain dialog is never answered, a process waiting on one is never killed. Do not press anything in the Hub app; no vehicle command; never change <private-server> DNS, resolver, WireGuard or network configuration. Never use pgrep -fl; never print process environments.

Finish with the RESULT block: `## RESULT M02-T07B`, `status: done | blocked`, `summary:` (first line exactly `signed in: <yes|no>; window 2: pending from <start> to <end> GMT`, then each pass line in one line: origin, refreshOwner, storeState, expiresAt, nextRefreshAt, vehicles, TeslaMate token fingerprint unchanged across window 1, positions advancing), `changes:`, `verification:`, `risks:`, `questions_for_g:`. UK English, no em dashes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T07B

## RESULT M02-T07B
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07B/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07B/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T07B -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
