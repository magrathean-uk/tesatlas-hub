# Brief EXPL-M02-T07-SHEET - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: Prepare the owner's step sheet for the first collection window and the first real Tesla sign-in of the Hub (task M02-T07), at hub main 32a354d. The owner is not a developer. Read the task block M02-T07 and the Definition of Done in the milestone file under /Users/owner/dev/source/teslatlas-service/.plan/milestones/ whose name starts with M02, DEC-085, DEC-088 and DEC-097 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md, then the Hub's own operator documentation under docs/ and the macOS app's sign-in and collection-window screens and the operator commands, in this worktree. Read only; no build, no cargo, no test run, no network, no Tesla traffic, nothing started. Do not open any TeslaMate source. Print no token, VIN, address or e-mail value. Answer in at most 40 lines, and write the same text to sheet.md in your work directory: (1) Owner steps, numbered, in plain words, exactly as he will see them: what he must have ready (Tesla account e-mail, password, the second-factor code, the Mac awake), which window or page appears and where the sign-in happens (inside the Hub app, or the default browser), what he types or clicks, what the screen shows when sign-in worked, what it shows while the window runs and when it has ended by itself, and what he does if Tesla asks for a captcha or the sign-in fails. Quote the on-screen titles and button texts from the source. (2) How the window's start and expiry are set: by whom (owner in the app, or an operator command), with the exact command or screen, and what enforces the automatic stop. (3) Operator steps around it that a worker runs, in order: preconditions to check, the commands, the one managed refresh, the evidence to capture for the receipt (the grant, the stop at expiry, the fence held, TeslaMate's token row unchanged and its positions advancing) and where each comes from, with no token value ever printed. (4) Anything the current build cannot do that the task block expects, each with the file and line that shows it. (5) How many minutes of the owner's attention the steps need, as a count of steps that need him, not an estimate of time.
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
The block starts with a line that is exactly: ## RESULT EXPL-M02-T07-SHEET

## RESULT EXPL-M02-T07-SHEET
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T07-SHEET/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T07-SHEET/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPL-M02-T07-SHEET -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
