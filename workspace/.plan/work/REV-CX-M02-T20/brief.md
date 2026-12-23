# Brief REV-CX-M02-T20 - independent review of M02-T20 at 7a47832

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `7a47832` (branch `task/M02-T20-relock-go-xcode`). Review `git diff 32a354d...7a47832` only.
- Criteria: the block "### M02-T20" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on 7a47832, one job: scripts/build-macos-app.sh --check-go-toolchain, scripts/test-go-toolchain-selection.sh, scripts/test-go-proxy-evidence.sh and scripts/test-fleet-telemetry-evidence.sh all passed; the six subjects were built once with the new toolchain. Not run: the app build itself, the AppKit suite. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip 7a47832 is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M02-T20: read files there. The diff is `git -C /Users/owner/dev/source/teslatlas-service/hub diff 32a354d...7a47832` (two commits). Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-3 and no review has been done yet: say so first. This is a risk:high task: it re-locks the pinned build toolchain and the digests of built components (a supply-chain lock). Read the author's report /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T20/result.md with notes.md and evidence.md, the survey /Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T18-PATH/answer.md part A, and DEC-112 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md. Judge: (a) the diff changes values only (versions, paths, digests, sizes): no check, comparison or refusal in any script or test was loosened, removed, reordered or made optional, and the pin is still one exact identity for Go, clang, Xcode and SDK. (b) the recorded identities are internally consistent: the Go version constant is the same in every place it is written; the lock's build host matches the documented toolchain; the Linux sidecar lock rows equal the Linux subjects in the proxy lock and the bridge lock; the legal lock's bridge_lock_sha256 is the digest of the bridge lock as committed (compute it). (c) the author also changed PATCH_SHA256 and the bridge lock's patch_sha256: they say the old value predated commit fadcafc, which renamed a test fixture inside the tracked overlay patch. Verify from git history that the tracked patch file is byte-identical to what fadcafc committed and that the new digest is the digest of that file, so the re-lock adopts no unreviewed patch content; say what changed inside the patch at fadcafc. (d) no dependency version, go.sum entry or module source changed. (e) anything that still names the old toolchain or digest and would mislead a builder; docs/legal/** and provenance-manifest.json were left alone on purpose, list what is stale there. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T20/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T20/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 7a47832`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M02-T20

## RESULT REV-CX-M02-T20
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T20/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T20/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M02-T20 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
