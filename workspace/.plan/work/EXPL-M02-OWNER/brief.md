# Brief EXPL-M02-OWNER - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: Two owner-facing unknowns of the owner sign-in stack, to answer read-only at this commit (481f912) with path:line, at most 35 lines, no code quoted beyond names. Background: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T13-F1/result.md (a local write of a sign-in that had already begun may finish after the collection window is handed back; the service's setup reply waits for that write). Question A: the Mac app runs the setup command with a timeout (about 5 minutes; find it in macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift). Trace exactly what the owner is shown in each of these cases, and whether the app can ever say the sign-in failed or was refused while the service has in fact stored the Hub's own token pair: (1) the setup command returns signed_in with vehicleDiscovery failed and code window_closed after a stall; (2) the app's timeout fires while the service's write is still stalled and the write then completes; (3) the app is quit or the retry grant expires during the stall. For each: the message key shown, whether a retry is offered, what the next sign-in attempt or the next window does with the stored pair (does the app or the service then report the account as signed in, and how would the owner find out), and whether any path leaves the owner believing nothing is stored while a valid pair sits in the vault. Say plainly yes or no for case 2, the one that matters. Question B: a publication that stalls after the discovery commit can leave pack files without a finalised sequence (src/storage/db/import_finalization.rs near 1526 and the publication path used by discovery). Are such orphan pack files ever deleted, by what code and when (next start, next publication, garbage collection, never), and can an orphan be mistaken for a published pack by sync, backup or restore. If either answer shows a real owner-facing fault, name the smallest change that removes it.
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
The block starts with a line that is exactly: ## RESULT EXPL-M02-OWNER

## RESULT EXPL-M02-OWNER
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-OWNER/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-OWNER/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPL-M02-OWNER -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
