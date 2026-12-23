# Brief REV2-CX-M02-T22 - independent review of M02-T22 at b36b7ae

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `b36b7ae` (branch `task/M02-T22-first-start-idle-state`). Review `git diff 1414b60...b36b7ae` only.
- Criteria: the block "### M02-T22" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on b36b7ae: scripts/test-macos-appkit-focused.sh with six classes (OnboardingWindowControllerTests, HubLocalizationTests, HubControllerTests, OnboardingWindowControllerEntryTests, OnboardingWindowControllerOwnerTests, OnboardingHubControllerTests) pass after a helper fix; layout and name-policy gates pass. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: RE-CHECK, not a new review. You (Codex) reviewed M02-T22 at 1414b60 and asked for changes: your review is /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T22/result.md (four blocking, one docs point). The author (Sonnet) answered in one commit, b36b7ae: read it in the worktree /Volumes/4TB/dev/worktrees/hub/M02-T22 and take `git -C /Users/owner/dev/source/teslatlas-service/hub diff 1414b60...b36b7ae`; read hub/.plan/work/M02-T22/result.md. Judge ONLY whether each of your five findings is closed and whether the diff breaks anything it touches; per finding closed or open with file and line; anything new on unchanged code goes under "For the backlog". Weigh: the whole-row click (a click on icon, title, description, empty space and radio selects on the first click; is there a test that clicks those places); the idle state keyed on the refusal code and following the real window state (a read-only window check when the page shows or the owner returns; no fast polling); faulted, unreadable or recovery-pending windows show their own line, never the healthy notice; close stays enabled while the Hub runs; the docs. The author changed a helper in OnboardingWindowControllerEntryTests.swift (outside the first file list, now added by the lead) because the page's new read-only window check counted as a sign-in effect in three legacy entry tests: say whether that change keeps those tests meaningful or weakens them. The author ran the six focused classes once: first run three failures, then pass after the helper fix. End with verdict approve or changes-required..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T22/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T22/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b36b7ae`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M02-T22

## RESULT REV2-CX-M02-T22
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T22/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T22/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M02-T22 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
