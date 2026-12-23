# Brief REV3-CX-M02-T21 - independent review of M02-T21 at baaed40

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `baaed40` (branch `task/M02-T21-owner-sign-in-starts-service`). Review `git diff 32a354d...baaed40` only.
- Criteria: the block "### M02-T21" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on baaed40, one job: cargo test --locked idle_start 5 passed; cargo test --locked fresh_install_journey 5 passed, including the real-binary journey; the focused tmutil and exclusion tests 3 passed; scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests passed; cargo check --locked --tests clean. Not run: the whole Rust suite, the full AppKit suite, any real install. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip baaed40 is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M02-T21: read files there. Round 3 is `git -C /Users/owner/dev/source/teslatlas-service/hub diff a1591d7...baaed40` (five commits); the whole change is 32a354d...baaed40. Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-1. This is the final re-check, of three points only: the three blocking findings of your result /Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/result.md. For each say closed or not closed, judging the round-3 diff against the finding, and whether its regression test would fail if the fix were reverted. The ruling that set this round is DEC-116 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md (its five conditions); the author's design is /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T21/design.md section "Round 3", the report result.md and evidence-r3.md. Judge: (1) finding 1: a service started idle whose sign-in configured a car writes the collection interval itself and reloads the collector before setup answers; after that the Hub collects inside an open window, never outside one, and starts again after a stop or reboot, with no manual file edit anywhere in the route; say what happens if the write or the reload fails part way, and note the author's remark that the served sync identity digest refreshes only at the next start. (2) finding 2: the marker file hub-setup.json beside the catalogue is checked before hub.sqlite is created or initialised; a configured Hub whose catalogue is missing, truncated to an empty database, or replaced by one with another installation id refuses to start; an existing Hub from before this change gains the marker at its next start: can that first start be fooled, and can the marker itself be lost or forged into letting a configured Hub start as new. (3) finding 3: the journey test drives the real service binary on a fresh data folder through idle, an open window, sign-in, the interval set by the setup, one completed collection through a Tesla double, a stop and start, still configured, nothing collected outside the window, with no import and no configuration write by the test. (4) the hard limit of DEC-116 condition 4: the doubles (window authority anchor, time source, a plain-HTTP loopback Owner API base in src/api/owner_api.rs, the fakes module) exist only under the test-only feature journey-doubles; prove to yourself that no plain debug build and no release build can have them: the self dev-dependency in Cargo.toml and Cargo.lock, the compile_error guard, and whether any environment variable, flag, configuration key or command in a build without the feature changes behaviour; say whether the release-configuration test really proves it. This is the security-relevant part: be exact. (5) one more change rides in this round by ruling DEC-119: the time allowed for the secrets backup exclusion command goes from 10 s to 30 s in src/auth/credential_keys.rs, because on this Mac the command takes 11 s; confirm nothing else about the exclusion changed and a timeout or failure still refuses the sign-in with nothing stored. DEC-107 applies: report real faults, not extra hardening. Own-code rule: never open TeslaMate's source. No builds or test runs. Report only findings still open or new faults in round 3. For each: file and line, why it is a fault, the smallest fix, the test that would catch it..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M02-T21/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M02-T21/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: baaed40`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV3-CX-M02-T21

## RESULT REV3-CX-M02-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M02-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M02-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV3-CX-M02-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
