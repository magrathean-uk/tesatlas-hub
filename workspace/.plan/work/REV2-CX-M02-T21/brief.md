# Brief REV2-CX-M02-T21 - independent review of M02-T21 at a1591d7

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `a1591d7` (branch `task/M02-T21-owner-sign-in-starts-service`). Review `git diff 32a354d...a1591d7` only.
- Criteria: the block "### M02-T21" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on a1591d7: cargo test --locked idle_start 5 of 5 passed; scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests passed; cargo check --locked --tests clean; layout, provenance and name-policy gates pass. Not run: the whole Rust suite, the full AppKit suite, HubServiceLifecycleTests, any real install. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip a1591d7 is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M02-T21: read files there. Round 1 was 32a354d...0c8ac1b; round 2 is `git -C /Users/owner/dev/source/teslatlas-service/hub diff 0c8ac1b...a1591d7` (four commits); the whole change is 32a354d...a1591d7. Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus (round 1 on claude-4, round 2 on claude-1). This is the one re-check of a repair: your earlier review is /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T21/result.md. For each of its four findings say closed or not closed, judging the round-2 diff against the finding, and whether its regression test would fail if the fix were reverted. Round 2 also widened the task into the Rust service by ruling DEC-115 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md: the service starts idle when nothing was ever configured. That part is new code: review it fully against the block's Round 2 lines and the author's design /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T21/design.md, report result.md and evidence-r2.md. Judge in particular: (a) idle is kept: in the never-configured state nothing can reach Tesla, the collector is off, no token exists, the service answers on loopback only, and the App is refused clearly as DEC-106 and DEC-103 require; no request, timer or task can leave idle except a sign-in inside an open window. (b) "never configured" cannot be confused with "configured but broken" or with a store that lost a file: say exactly what on disk decides it, and whether deleting or corrupting one file of a configured Hub could make it start idle and look healthy. (c) the author states that after sign-in the collector stays off until the owner sets [collector] interval_seconds and restarts, and that until then a stopped Hub with a login refuses to start. Trace what the Mac app does after a successful owner sign-in on a fresh Mac ("Teslatlas Hub is ready", "Start Hub"): does the person end with a Hub that collects inside the open window and that starts again after a reboot, without editing a file by hand? If not, that is a blocking fault of this fix: say the smallest change that makes the ordinary path complete. (d) the real-binary test: does it drive the real service binary on a fresh data folder from start to idle, and what exactly is only proven in process (window open, sign-in, collection) and why; is the reason given (login Keychain, SNTP) sound, and is there a gap a real install would hit. (e) the clean-up receipt: it authorises removal only for an installation this attempt created; a failed removal is reported and finished by the next press. DEC-107 applies: report real faults, not extra hardening. Own-code rule: never open TeslaMate's source. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix, the test that would catch it..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: a1591d7`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M02-T21

## RESULT REV2-CX-M02-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M02-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
