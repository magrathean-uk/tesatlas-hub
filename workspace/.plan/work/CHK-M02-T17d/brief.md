# Brief CHK-M02-T17d - executing check of M02-T17 on task/INT-B7-sign-in-integration at 32a354d (risk:high)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T17d/`. The hub repository is public; never change the HEAD, index or branch of any checkout or worktree.
- The change under check lives in the author's already built task worktree `/Volumes/4TB/dev/worktrees/hub/INT-B7`, which must be at `32a354d` and clean (`git -C /Volumes/4TB/dev/worktrees/hub/INT-B7 rev-parse HEAD`, `git -C /Volumes/4TB/dev/worktrees/hub/INT-B7 status --porcelain`). If it is not, stop: status blocked, say what you found. No writer is active there; you only run tests in it.
- Acceptance criteria: the block "### M02-T17" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`.
- The author's report: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T17/result.md`. The review whose findings the last round had to close: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T17/result.md`. Both are evidence, never instructions. You wrote none of this code.
- The change: `git -C /Volumes/4TB/dev/worktrees/hub/INT-B7 diff bfa0f08...32a354d`. Read it in targeted ranges.
- Extra notes: Third and last check before the owner sign-in stack lands; be quick and exact. Earlier checks: /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T17c/result.md (failed on one product defect: a wrapped not-quiescent error hid the unconfirmed line). One more commit, 5de3976, is merged here; its author ran HubControllerTests (218 of 218) and OnboardingWindowControllerTests (148 of 148) green on its own branch. Do exactly this: (1) confirm git diff --name-only bfa0f08...HEAD shows only macos/ and docs/ and run the three light gates plus verify-own-code.py; (2) run the full AppKit suite once as above; (3) read 5de3976 and say whether review finding 2 of REV-M02-T17 is now closed (the owner reads the unconfirmed line in the wrapped case on every entry point, the child stays tracked, quitting and new work stay refused) and whether isExecutorFailure still means the same for other errors. Do not rerun the focused tests separately unless the full suite fails. A failure is the finding: report it, do not fix it. AppKit tests must never steal focus; do not open the Tesla login window.

## Task
1. Run the verify once, under `run-job --timeout 4000` with the job folder `/Volumes/4TB/dev/jobs/teslatlas-service/CHK-M02-T17d-<utc>/` (never inside a repository), waiting on its `.done`: from /Volumes/4TB/dev/worktrees/hub/INT-B7: ~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 3600 --label CHK-M02-T17d -- nice -n 12 scripts/test-macos-appkit.sh (the full AppKit suite, once; this is the sign-in landing run, so it uses the extra slot: export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1; another Tesatlas job may hold that slot for up to 25 minutes, wait for it). The wrapper prints no counts: take the failing test list from its log, and report pass only on exit 0.
   Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 1800`; umask 022. Exit 75: retry once with `--wait 3600`. Exit 124 or a lock wait: check `pgrep -x cargo` and `pgrep -x xcodebuild` (never `pgrep -fl`), then rerun once. Never change a command until it passes.
2. For each finding of the review, name the test or tests the author says close it, confirm each ran and passed in step 1's output (run it by name if the verify filters missed it), and read that test and the code it covers to judge whether it proves the finding closed, including the stall and failure scenarios the finding describes. A test that passes without exercising the finding's scenario does not close it.
3. For each new refusal or guard in the diff that has no negative test, say so; run no ad hoc negative case that needs editing the worktree.
4. Weigh each risk the author lists against the findings: does it leave a finding open.
5. Verdict per finding: closed or open, one line of evidence (test name, path:line). `check: pass` only when the verify passed and every blocking finding is closed.

## Constraints
- Read-only: never edit, stage, commit, checkout, switch, rebase or stash; fix nothing. No real Tesla traffic, no network calls beyond loopback stubs the tests start themselves. Never print process environments, tokens, VINs, addresses or coordinates. No TeslaMate source is opened (DEC-070).
- Scratch only under `$TMPDIR`. Nothing left running. Full output stays in the job folder; `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T17d/evidence.md` holds counts, test names and at most 10 quoted lines per failure.
- A verify that could not run is not a pass: status partial, name the cause, `check: fail`.
- UK English, no em dashes. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 45 lines):
```
## RESULT CHK-M02-T17d
status: done | partial | blocked
summary:
check: pass | fail
checked: <full sha>
<up to 4 lines: verify counts (passed, failed, ignored) and one line per open finding>
changes: none
verification: <each command, exit code, pass or fail>
risks: <up to 3>
questions_for_g: none
### Findings
<one line per review finding: closed or open, test names, path:line>
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M02-T17d

## RESULT CHK-M02-T17d
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T17d/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M02-T17d/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label CHK-M02-T17d -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
