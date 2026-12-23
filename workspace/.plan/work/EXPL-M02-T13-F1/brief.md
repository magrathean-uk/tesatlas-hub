# Brief EXPL-M02-T13-F1 - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: Fact sheet for a design decision, at this commit (a06464b), at most 45 lines, facts with path:line, no code quoted beyond names. Background: an executing check (/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T13/result.md and evidence.md beside it) found that the collection window is now handed back by +55 s of its 60 s closing grace, but a local write already inside a mutation of write_under_authority (binding insert, key publication, replace_credential_pair_with_commit, aftercare phase_b, discovery transaction commit, publication snapshots) that stalls past the handback still completes afterwards. The review finding is number 1 in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/result.md. Answer: (1) What exactly does handing the window back release (host claim, vault custody, egress permission), who may act after it (the collector in a later window, another process, TeslaMate is a separate product and never touched), and can any Tesla send happen after handback because of a late local write. (2) What do the design sheet and operations docs in this repository and the milestone block M02 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md actually require about local writes after the window is handed back or closed: quote the rule locations; say plainly if no such rule exists and the only rule is about Tesla traffic and the 60 s bound. (3) For each of the six stall points: is it one SQLite transaction, a file write, or multi-step; what partial states can exist if it lands after handback; is each state already consumed safely (validated, ignored or purged) at the next window open, next start or next sign-in, with the code that does so. (4) Concrete harm scenarios, if any, of a late landing: a pair stored that the owner believes refused, a binding or key left behind, cars configured after closure, a collector restart racing the late commit. (5) Feasibility in this codebase, in one or two lines each: (a) a fence value checked inside the same SQLite transaction as each mutation so a commit that starts after handback fails; (b) two-phase pending then activate, with pending rows purged at next open; (c) reporting the outcome as unknown and reconciling at next open; (d) leaving it and documenting the residual. Say which of these the existing code already half-implements.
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
The block starts with a line that is exactly: ## RESULT EXPL-M02-T13-F1

## RESULT EXPL-M02-T13-F1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T13-F1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T13-F1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPL-M02-T13-F1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
