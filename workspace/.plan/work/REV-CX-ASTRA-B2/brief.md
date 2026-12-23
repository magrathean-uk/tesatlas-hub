# Brief REV-CX-ASTRA-B2 - review of the hand-made parts of the batch 2 intake

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, branch `task/ASTRA-B2-INT-astra-b2` frozen at `7d90afd2` (base `task/M09-T12-fleet-app`). Read with `git show`, `git diff`, `git grep`; do not check out, switch branches or build anything (the owner's Mac is busy; no cargo).
- The branch merges 28 reviewed pull requests. Only the parts a person wrote at intake need your review:
  1. `32691fc0` fix(sync): release the head snapshot before the physical pack checks (Astra P09-F02), after merge of #62 `c560e3c2`.
  2. `426d73f4` fix(coverage): leave the backup's stop out of restored gaps after a deferred seal (Astra P06-F09), after merge of #108 `f0c50813`.
  3. The conflict resolution in merge `be09f211` (#107 onto #96, `drive_requests` in `src/collection/collector/tick.rs`): does it keep both intents?
  4. `7d90afd2` docs(collector): the configuration guide now says an offline software install keeps being read.
- The readers' notes that named each change: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/part-06.md`, `part-09.md`, `part-04.md`; the integration log: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/integration.md`.

## Task
For each of the four: is it correct, does it do exactly what the reader named and no more, and does the merge resolution lose either side's behaviour? Report every defect once with file, line and a concrete failure (state, event, wrong outcome). Correctness only, no style.

## Output
`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B2/findings.md`: verdict `approve` or `changes required`, then the findings.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-ASTRA-B2

## RESULT REV-CX-ASTRA-B2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-ASTRA-B2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
