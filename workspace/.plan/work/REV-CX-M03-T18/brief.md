# Brief REV-CX-M03-T18 - independent review of M03-T18 at c46b9ec

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `c46b9ec` (branch `task/M03-T18-seam-repair-store`). Review `git diff efd3c48...c46b9ec` only.
- Criteria: the block "### M03-T18" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on c46b9ec: cargo test --locked --lib seam_repair_store (9 passed) and import_seam_schema (8 passed); each new test failed on the commit before its fix; cargo check --locked --tests clean. Not run: cargo test --locked --lib import_seam, the whole library suite. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip c46b9ec is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M03-T18: read files there. The diff is `git -C /Users/owner/dev/source/teslatlas-service/hub diff efd3c48...c46b9ec` (four commits: failing tests then fix, twice). Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-4. This is the re-check of a repair. Part one answers your earlier reviews /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/result.md (finding 1) and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T15/result.md (findings 1 and 2): for each of those three findings say closed or not closed, judging only the diff against the finding, and say whether its regression test would fail if the fix were reverted. Part two is new code with no review yet: the author found the same two defect classes in the charge path and fixed them (open charge and its samples at handback; inherited charge kept on replay): review that part fully. Read the author's report /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T18/result.md and design.md. Also judge two things the author states: (1) promotion now keeps a Hub-owned open drive or charge whenever the vehicle has coverage: can that keep a session open that should have been closed or replaced, or leave two open sessions; (2) an open session the seam keeps is never published until the Hub collects again or a later source copy covers it: is that a correctness fault of this repair or a separate collector matter (the author says the fix belongs at handback in src/collection/window/controller.rs and src/runtime/operator/admission.rs). DEC-107 applies: report real faults, not extra hardening. Own-code rule: never open TeslaMate's source. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix, the test that would catch it..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c46b9ec`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T18

## RESULT REV-CX-M03-T18
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T18 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
