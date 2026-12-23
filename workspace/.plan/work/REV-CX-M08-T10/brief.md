# Brief REV-CX-M08-T10 - review the Hub app pre-beta batch at 0dd2c0c

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub` (public), frozen commit `0dd2c0c` (branch `task/M08-T10-hub-app-prebeta`, on main da80b1d). Read with `git show`/`git grep`/`git diff da80b1d..0dd2c0c` at that commit; do not check out or switch branches.
- Criteria: block "### M08-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`. Decisions DEC-149 and DEC-152 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (read only those two entries). The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T10/result.md` (claims to be checked, not trusted).
- The author is Claude; you are the other-vendor reviewer. This is the one review round: list every defect class now.

## Task
1. Correctness against each criterion, with path:line evidence. Be adversarial on the security-relevant part first: `setup_lan_tls` in `src/application/main/pairing.rs` and its callers (private key generation and storage: file mode, directory mode, atomic write, what happens when a key or certificate already exists or only one of the pair exists; certificate shape per DEC-152: P-256, the Mac's .local name, 397 days; the bind change to 0.0.0.0:8443 and whether anything unauthenticated becomes reachable on the LAN that was loopback-only before; the config rewrite and what it can lose or corrupt, including a crash mid-write; whether the pairing link or any token can reach a log, stdout capture, crash report or the pasteboard beyond the explicit Copy).
2. Import History from the app: the stop, import, restore-config, restart sequence on every failure path (import fails, stop fails, restart fails, app quits mid-import); can the service be left stopped, or the config left changed, with the user told it succeeded? Does it respect the collection-window rules (no Tesla traffic outside a window)?
3. AppKit tests: no focus stealing, no login or default keychain use, private pasteboard.
4. Anything outside the task's files line, and any new blocking regression.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T10/findings.md`: numbered findings with severity (blocking / should-fix / note), path:line, the concrete failure scenario and the smallest fix.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 0dd2c0c`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T10

## RESULT REV-CX-M08-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
