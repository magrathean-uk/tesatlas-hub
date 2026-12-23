# Brief REV-CX-M02-T22 - independent review of M02-T22 at 1414b60

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `1414b60` (branch `task/M02-T22-first-start-idle-state`). Review `git diff 1c7aa56...1414b60` only.
- Criteria: the block "### M02-T22" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 1414b60: swiftc typecheck pass; scripts/test-macos-appkit-focused.sh OnboardingWindowControllerTests HubLocalizationTests HubControllerTests pass. Not run: the full AppKit suite, OnboardingWindowControllerEntryTests, OnboardingWindowControllerOwnerTests, OnboardingHubControllerTests. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You are the other-vendor reviewer (Codex); the author is a Claude model (Sonnet) and no review has been done: say so first. The code is NOT in this checkout: read it in the worktree /Volumes/4TB/dev/worktrees/hub/M02-T22 (branch task/M02-T22-first-start-idle-state, head 1414b60) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 1c7aa56...1414b60`. Read the block M02-T22 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md (it lists G's design faults from his own first start; look at the two screenshots it names) and hub/.plan/work/M02-T22/result.md. Judge against every line of the block: (a) the idle state: with no open window the page says Hub is set up and running, no error line, no sign-in action, Done closes set-up and leaves the service untouched; how the idle state is recognised (the author compares the refusal TEXT with HubController.signInRefusal(code: "window_closed")): is that robust in every locale and against a different refusal (service not running, start failure, a faulted window), and should it compare the code instead; (b) with a window open the sign-in path is exactly as before (one action, Connect Tesla, opens the Tesla window; the author could not press it): read the code path; (c) the block line added by G after dispatch: on "Choose how Hub connects" one click anywhere on the Owner sign-in or Fleet Telemetry row (icon, title, description, empty space, radio) must select it on the first click every time; G found it needs several clicks. The author's result does not mention it: find whether the row is still selectable only on part of its area, and name the smallest fix and the test; (d) the stray focus ring, the Fleet line wording, the centred header, notice cards with an icon, the close button enabled once the service runs; (e) every new line present in all 56 locales, the removed keys not used anywhere; (f) the author did not run OnboardingWindowControllerEntryTests, OnboardingWindowControllerOwnerTests or OnboardingHubControllerTests, which also drive this page: read them and say whether any would now fail; docs/operations/collection-windows.md still shows the old line; (g) the new tests would fail without the change and none was weakened. No accessibility findings (standing exclusion). For each finding: file and line, why, the smallest fix. List every defect class now; one repair round follows..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T22/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T22/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1414b60`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M02-T22

## RESULT REV-CX-M02-T22
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T22/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T22/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M02-T22 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
