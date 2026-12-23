# Brief REV5-CX-M02-T21 - independent review of M02-T21 at f24614a

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `f24614a` (branch `task/M02-T21-owner-sign-in-starts-service`). Review `git diff 32a354d...f24614a` only.
- Criteria: the block "### M02-T21" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on f24614a, one job: cargo test --locked idle_start 5 passed; cargo test --locked fresh_install_journey passed (2 unit, 4 integration), the schema-empty case included, which failed on the direct Serve before the fix; scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests passed; cargo check --locked --tests clean. Not run: the whole Rust suite, the full AppKit suite, any real install. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip f24614a is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M02-T21: read files there. The last step is the single commit `git -C /Users/owner/dev/source/teslatlas-service/hub diff 56464d8...f24614a`. Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-1. This is one look with ONE question, by ruling DEC-121 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md, about the one finding of your result /Users/owner/dev/source/teslatlas-service/.plan/work/REV4-CX-M02-T21/result.md: with no marker and a surviving credential keyring, is a non-zero, schema-empty SQLite replacement of the catalogue (application_id 0, user_version 0, no schema) now refused before any initialisation at BOTH entry points, the start check (preflight) and a direct Serve start? Answer yes or no on the first line of your summary as "answer: yes" or "answer: no", and give the verdict line as approve for yes and changes-required for no. Say in two or three lines why, with file and line, and whether the regression case would fail if the fix were reverted. Also confirm in one line that an intact current catalogue and an intact catalogue from before the marker still start. Anything else you notice is not part of the verdict: list it under a heading "Backlog notes" in at most five lines; it does not block. The author states one limit: a schema-empty file that SQLite cannot open read-only (for example one with a hot rollback journal) is still left to the start, as other opening errors were before; put your view of that under Backlog notes. No builds or test runs..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV5-CX-M02-T21/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV5-CX-M02-T21/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: f24614a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV5-CX-M02-T21

## RESULT REV5-CX-M02-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV5-CX-M02-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV5-CX-M02-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV5-CX-M02-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
