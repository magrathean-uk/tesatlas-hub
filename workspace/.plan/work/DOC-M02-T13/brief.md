# Brief DOC-M02-T13 - correct the window close paragraph in the operations doc (docs only)

## Context
- Hub worktree on your own branch, cut from `task/M02-T16-owner-sign-in-wording` (481f912), the tip of the owner sign-in stack. The hub repository is public.
- Facts, with path:line: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T13-F1/result.md` (and `notes.md` beside it) and `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T13/result.md`. In short: when a collection window closes, new sign-in work is refused from +40 s of the 60 s closing grace and the window is handed back by +55 s at the latest; a local write that had already begun and then stalls can still complete after the handback; it sends nothing to Tesla (a cancelled permit never revives), lands whole or not at all, and is taken up at the next vault open, sign-in or window.
- `docs/operations/collection-windows.md:176-178` reads as if an in-flight write always ends by the handback. That is wrong.

## Task
1. Correct that paragraph, and any other sentence in `docs/operations/collection-windows.md` that makes the same claim, so it states exactly the behaviour above in plain operator language: what is guaranteed (no Tesla traffic after the handback; the 60 s bound; nothing new starts after the lapse), what is not (a local write already under way may finish afterwards), and what the operator sees (the `setup` reply waits for that write; a later window or sign-in picks up the stored state). Confirm each statement against the code at this commit before writing it; if the code disagrees with the facts above, stop and report instead of writing.
2. Change no code and no other file. `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py` and `python3 scripts/verify-name-policy.py --strict` must still pass.

## Constraints
- Docs only, one commit with an explicit pathspec, conventional message `docs(M02-T13): ...`. No push, no merge, no rebase, no amend. UK English, no em dashes. No VINs, addresses, coordinates or credentials. No TeslaMate source is opened (DEC-070).

## Done when
Finish with this block and nothing after it:
```
## RESULT DOC-M02-T13
status: done | partial | blocked
summary: <commit id; the corrected sentences in at most 4 lines>
changes: <paths>
verification: <the three gates, pass or fail>
risks: <up to 3>
questions_for_g: none
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DOC-M02-T13

## RESULT DOC-M02-T13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DOC-M02-T13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DOC-M02-T13/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label DOC-M02-T13 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
