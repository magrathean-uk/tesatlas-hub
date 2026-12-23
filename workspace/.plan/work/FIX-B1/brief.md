# FIX-B1 - fix open review findings #29, #50, #63

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` for the project rules (lane label tesatlas-FIX-B1; all rules apply).

Your branch is new, cut from `main` (2012bb8b, pushed), in the public repo magrathean-uk/tesatlas-hub.

## Inputs
- The issues: #29, #50, #63. Read each with `gh issue view N --repo magrathean-uk/tesatlas-hub` (read only: never comment, label or close).
- The triage rows for them in `/Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md` (where and the smallest change).
- Files in scope: docs/guides/configuration.md and the import guide under docs/guides.
#15 is NOT in scope (owner-controlled legal file). Docs only: verify by reading the code the text describes; no cargo needed beyond the gates.

## Task
1. For each issue, confirm the defect on your branch, then make the smallest correct fix with a focused test that fails before and passes after. If an issue is not reproducible or the fix would leave the files in scope, do not fix it: record why in notes.md.
2. Develop with `cargo check` through the lane; keep each file's style; never run `cargo fmt`.
3. One commit per issue, with pathspecs, a conventional message whose body ends with the line `Fixes #N`.
4. Run the named tests and `cargo clippy --locked --all-targets -- -D warnings` through the lane, then the four repository gates.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B1/notes.md`: per issue fixed or not and why, the verify commands with counts.

## Limits
No Tesla traffic, no Keychain call (never run `security`), the installed Hub is not touched, TeslaMate's source is not opened, `docs/legal/` is not edited. No change beyond these issues. No private paths (/Users, /Volumes, .plan) in anything committed.

## Done when
Each issue is fixed and tested or explained, clippy and gates pass, notes are written. End with the RESULT block.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-B1

## RESULT FIX-B1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-B1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-B1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label FIX-B1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
