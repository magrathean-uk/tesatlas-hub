# Brief REV-CX-M03-T19 - independent review of M03-T19 at 13833e7

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `13833e7` (branch `task/M03-T19-seam-repair-packs`). Review `git diff c46b9ec...13833e7` only.
- Criteria: the block "### M03-T19" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on 13833e7: cargo test --locked --lib seam_repair_packs 10 passed; eight of them failed on the commit before the fix; cargo check --locked --tests clean; layout, provenance, name-policy and own-code gates pass. Not run: the whole library suite. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Where the code is: your working directory is only the plan repository, not the code. The code under review is the Hub repository /Users/owner/dev/source/teslatlas-service/hub. The tree at this task's tip 13833e7 is checked out, clean, at /Volumes/4TB/dev/worktrees/hub/M03-T19: read files there. The diff is `git -C /Users/owner/dev/source/teslatlas-service/hub diff c46b9ec...13833e7` (three commits: failing tests, fix, one test correction). Change nothing in either place. You are the other-vendor reviewer (Codex); the author is Opus on claude-4. This is the re-check of a repair of your review /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T16/result.md (four blocking findings). For each of the four say closed or not closed, judging the diff against the finding, and whether its regression test would fail if the fix were reverted. Read the author's report /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T19/result.md, design.md and notes.md. Judge in particular: (1) finding 1 was closed by refusing the negotiated 1.4 physical route for any vehicle with the seam (406 on bootstrap and changes-since, prepared maps withheld, 1.3 clients get the planned 2.1 lineage): is the refusal complete (no 1.4 path still serves source-only history for such a vehicle), is it clear to a client, and does a vehicle without the seam still get 1.4 exactly as before. (2) finding 2: the successor state now holds each published form and a marker digest for left-out rows, and the source fingerprint covers the seam plan: can a changed decision still leave a stale row on a client, and can an unchanged replay now publish something; the author names one limit (a skipped source session overlapping only another source session keeps the old behaviour for its unchanged children): fault or acceptable. (3) finding 4: the seam is staged in a rolled-back transaction and applied at publication, where the journal must equal the staged changes: what happens when the store changed between staging and publication, and is a crash at every step safe. (4) the author changed files outside the task's list (src/storage/db/import_seam_ahead.rs, import_seam_publication.rs, import_finalization.rs, live_sync.rs, physical_v3_admission.rs); the coordinator accepted that; check live_sync really only had a function extracted. (5) three earlier tests of M03-T16 were adjusted because the seam no longer publishes ahead: was any assertion weakened. (6) "the first import after this change may tombstone a few covered rows that were never packed; clients ignore these": true for a client of each profile version. Each fix is said to serve charges and charge samples through the same code: confirm. DEC-107 applies: report real faults, not extra hardening. Own-code rule: never open TeslaMate's source. No builds or test runs. For each finding: file and line, why it is a fault, the smallest fix, the test that would catch it..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 13833e7`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T19

## RESULT REV-CX-M03-T19
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T19 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
