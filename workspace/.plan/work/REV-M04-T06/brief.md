# Brief REV-M04-T06 - independent review of M04-T06 at 59f59f7

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `59f59f7` (branch `task/M04-T07-orphan-delta-compaction-packs`). Review `git diff 32a354d...59f59f7` only.
- Criteria: the block "### M04-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: focused only: cargo test --locked --lib orphan_pack, 8 passed on 59f59f7; no whole suite yet. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: this one review covers two stacked tasks, the blocks '### M04-T06' and '### M04-T07' (commits 00ea78c, 5cb2844, 07c59c6, 95384a3, 59f59f7; authors' reports hub/.plan/work/M04-T06/result.md and hub/.plan/work/M04-T07/result.md, evidence only). You are NOT the other vendor: you are Opus on another account than the author, because Codex is out of capacity until 14 November; say so in the first line of your result. Judge: can the removal ever delete a pack that a catalogue row, a retired lineage, a concurrent publication or startup repair still needs (content-addressed files are shared); is the publication gate really held at every removal; is the original error always the one returned; does the change of publish_v2_delta to test-only leave any production caller without the gate; do the tests fail without the fix (read them: do they reach the failure after the pack write); and what the batch suite must cover (the write_guard tests whose call sites changed).
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M04-T06/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M04-T06/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 59f59f7`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M04-T06

## RESULT REV-M04-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M04-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M04-T06/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M04-T06 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
