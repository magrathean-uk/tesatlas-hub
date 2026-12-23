# Brief M02-T07-RUNBOOK - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: Write the operator runbook for Hub task M02-T07 (first owner-approved collection windows and the first real Tesla sign-in), so that the owner's start time is the only thing missing. Decided (DEC-110 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md): window 1 lasts 30 minutes from the owner's start time and holds the sign-in; window 2 lasts 60 minutes and starts 6 hours after the sign-in, same day, for the Hub's own managed refresh; no new code. Start from /Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T07-SHEET/sheet.md (a survey of hub main 32a354d with file and line references), the task block M02-T07 and the Definition of Done in the milestone file under /Users/owner/dev/source/teslatlas-service/.plan/milestones/ whose name starts with M02, DEC-085, DEC-088, DEC-097 and DEC-110, and docs/operations/collection-windows.md in this worktree. Read only: no build, no cargo, no test run, no network, no Tesla traffic, no window issued or opened, no service started, stopped or changed, nothing installed. You may run these local reads once each if the installed Hub exists on this Mac, and report only non-secret fields: which teslatlas-hub binary and app are installed and from which commit, whether the service is running, and the output fields of window status (trusted, phase). Never print a token, key, VIN, address, e-mail or a process environment. Do not open any TeslaMate source; its database schema and documented behaviour are fair inputs.
Write runbook.md in your work directory (no length limit there) and answer in at most 40 lines. The runbook holds, in order, with exact commands and START as the only placeholder: (1) preconditions and how each is checked, including that the installed build is the reviewed commit and what to do if it is not; (2) the keep-awake hold: started by the operator, not the owner, covering from before window 1 until after window 2 closes (about 7.5 hours), detached so it survives the chat (under run-job), with the exact caffeinate flags, what does not keep a MacBook awake (lid closed on battery, power settings: check with pmset -g, read only), and how the hold is ended; (3) window 1: host-id, issue, open, status, then the owner signs in, then status; (4) how the second window's start is computed from the sign-in time and the stored nextRefreshAt so that the refresh falls inside it with margin, and what to do if nextRefreshAt would fall outside a 60-minute window; (5) window 2: issue, open, status before and after the refresh, what proves the refresh happened without printing a token; (6) the evidence for the receipt and the exact read-only command for each item: the grant, the automatic stop at expiry, the fence held (no unresolved started refresh receipt), TeslaMate's token row unchanged (a digest of the row, never its value) and TeslaMate's positions advancing; say where the TeslaMate database connection comes from on this machine without reading any secret; (7) the receipt template /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T07/receipt.md that passes the task's verify command; (8) failure branches, each with what the Hub's status shows in the app's own words and the next step: sign-in cancelled or timed out, no cars found, the Mac slept through part or all of window 2, the refresh not due inside window 2, the access token expired before a refresh (does the Hub recover by itself in the next open window or must the owner sign in again), a restart of the Mac or the service between the windows. (9) One plain sentence for the owner: what he sees in the Hub app if the Mac slept through the second window, quoting the on-screen texts. List separately anything you could not settle from documentation and source alone.
- Starting points: the module map in `.plan/ARCHITECTURE.md` and the milestone files in `.plan/milestones/`.
- Paths below are relative to your working directory.

## Task
Answer the question for an orchestrator who will not open the code.
1. Locate the relevant code with rg and targeted reads.
2. Give the direct answer first, then the supporting facts, each with `path:line`.
3. When the question asks for acceptance criteria or a verify command, draft them in the milestone format: binary criteria, `- verify: <command>`, `- files: <paths>`.
4. Say what you could not determine and which file or command would settle it.

## Constraints
- Read-only: never edit, create or delete files; no git command that writes.
- No code excerpt longer than 3 lines; cite paths and lines instead.
- At most 20 shell commands; no full builds, no dependency installs.
- Facts carry paths; mark inferences "inferred".
- Answer only this question; no refactoring advice unless it asks for it.

## Done when
- `### Findings` holds the answer on its first line, then the supporting facts with paths, then the unknowns.
- Every claim about behaviour cites a `path:line` or a command you ran.
- The RESULT block is at most 30 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T07-RUNBOOK

## RESULT M02-T07-RUNBOOK
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T07-RUNBOOK/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T07-RUNBOOK/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T07-RUNBOOK -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
