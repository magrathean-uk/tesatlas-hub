# Brief {{TASK_ID}} - correct the window close paragraph in the operations doc (docs only)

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
## RESULT {{TASK_ID}}
status: done | partial | blocked
summary: <commit id; the corrected sentences in at most 4 lines>
changes: <paths>
verification: <the three gates, pass or fail>
risks: <up to 3>
questions_for_g: none
```
