# Brief REV-CX-M03-T20 - independent review of M03-T20 at efc4517

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `efc4517` (branch `task/M03-T20-handback-closes-sessions`). Review `git diff 13833e7...efc4517` only.
- Criteria: the block "### M03-T20" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on efc4517: cargo test --locked --lib seam_repair_handback 10 passed (9 failed before the fix) and seam_repair_store 9 passed; cargo check --locked --tests clean; gates pass. Not run: the whole library suite. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip efc4517 is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M03-T20: read files there. The diff is `git -C /Users/owner/dev/source/teslatlas-service/hub diff 13833e7...efc4517` (four commits). Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-4. This is the re-check of a repair of your re-check /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/result.md: finding 1 (blocking: promotion restores the wrong activity phase) and finding 2 (sessions open at handback stay unpublished; the follow-up you asked for). For each say closed or not closed, judging the diff against the finding, and whether its regression test would fail if the fix were reverted. The handback closing is new behaviour: review it fully. Read the author's report /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T20/result.md and design.md. Judge in particular: (1) the new lifecycle event handback closes the open drive and the open charge at their last evidence, inside the transaction that records the handback or seals a restored window, once: can it close a session that is still being collected (a window still open, a second window opened meanwhile, a local write under way as DEC-097 allows), close twice, or fail to close on one of the handback paths (expiry, operator close, the admission mirror, restore sealing); (2) "last evidence" is right for a drive and for a charge, and the author's two risks: a seeded open session with no Hub observation keeps its phase; the admission mirror dates the event at that window's close even when a later window left the session open; (3) the promotion phase is now taken from the final open session (open drive Driving, else open charge Charging): any state where both, neither or a stale one stands; (4) the T18 open-drive fixture gained an odometer so a close keeps the drive: does that hide a case where a real open drive without an odometer reading would be dropped at close; (5) existing tests that hand back or seal with open sessions now see them closed: was any assertion weakened to fit. DEC-107 applies: report real faults, not extra hardening. Own-code rule: never open TeslaMate's source. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix, the test that would catch it..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T20/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T20/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: efc4517`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T20

## RESULT REV-CX-M03-T20
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T20/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T20/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T20 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
