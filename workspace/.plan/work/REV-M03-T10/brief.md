# Brief REV-M03-T10 - independent review of M03-T10 at f73f835

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `f73f835` (branch `task/M03-T10-apply-import-seam`). Review `git diff 1b5319c...f73f835` only.
- Criteria: the block "### M03-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: cargo check --locked --tests passed; cargo test --locked --lib import_seam passed on f73f835 (11 tests); layout, provenance, name policy strict and own-code gates passed. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Same-vendor review on another account (the authors were Opus on claude-3 for M03-T04 and Opus on claude-1 for M03-T10; Codex capacity is used up until 14 November, and the milestone's other-family review M03-T06 follows then), state that in your summary. The diff 1b5319c...f73f835 holds both halves of the import seam: M03-T04 (the plan, block '### M03-T04') and M03-T10 (applying it in the store, block '### M03-T10'). Correctness only, most important first: (1) can any drive, charge, position or charge sample be stored twice or lost across window open, window close and handback to import, including a replay, a second window, a row that straddles a window edge, and a source that rewrites a row's times inside a window (the author's own third risk); (2) the id translation to 2^50+id: collisions with real ids, stability across replays, every reader and writer of those ids (packs, sync, exports, backups) seeing a consistent id, and the author's risk that packs still carry untranslated source ids for synced clients: is that a defect now or only once a client syncs a Hub-collected row; (3) tombstones and supersession: can a Hub-collected row be wrongly superseded by an import, or an imported row hide a Hub row; (4) the high-water marks now reading the row id: every caller agrees; (5) publication refused while a window is not handed back: no path bypasses it; (6) do the 11 tests go through the real store path and assert what their names say. List the author's three risks as blocking or not, each with the required fix. Read-only; run no builds or suites..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T10/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T10/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: f73f835`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M03-T10

## RESULT REV-M03-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M03-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
