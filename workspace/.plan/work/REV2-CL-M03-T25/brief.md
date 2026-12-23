# Brief REV2-CL-M03-T25 - yes or no on the repaired import with broken drives

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Frozen commit `6f0ba898` (branch `task/M03-T25-broken-drives`). This round covers the repair only: `git diff 03489619..6f0ba898` (five commits, ten files under `src/import/source_db/` and `src/application/main/migration.rs`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A GPT model (Codex) wrote it.
- The review of 03489619 by a Claude model: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M03-T25/findings.md` (B1, S1 to S4, three notes). What the repair was told to do, with the lead's rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M03-T25-repair.md` (five points). The writer's receipt: `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/repair-evidence.md`. Claims to be checked, not trusted.
- Reported executing results at 6f0ba898: all-target check; 12 broken_drive tests; 490 import tests; Clippy with -D warnings; the repository gates. The two native imports were not run again (the writer says their counts, 31 and 83 broken rows, do not change).

## Task
1. For each of B1 and S1 to S4: fixed or not at 6f0ba898, with path:line.
2. Look hardest at:
   - B1: the positions of the one open drive handed over to the lifecycle are no longer detached, in the direct path, the staged path and the projection; the parity check counts them as held by the open session; and the new test really drives import, lifecycle close and a second import and asserts one form per position id;
   - S1: a test of the production path (direct or staged) that follows a base which omitted the positions of broken rows and gets one successor delta with exactly those positions; and what became of commit e9c884ae's fingerprint versioning: removed, or justified by a production caller;
   - S2: the number reported to the owner counts broken rows by shape (no end, no distance, one position), including a terminal broken row, rows tied on start time and the last row of a run at the end; and the field names say what they count;
   - S4: the new accounting check that fails an import: can it fail an import of a valid source? Walk through a drive still in progress with many positions, a completed drive that is skipped for another legitimate reason, a car with no drives, and two cars. Can it be bypassed so that a completed drive's positions are detached without it noticing?
   - whether the writer is right that the native counts cannot change: does any ruling change which rows count as broken or which positions are detached on the owner's two copies (31 and 83 unclosed one-position rows, none handed over)?
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M03-T25/findings.md`.

Blocking means: imported data can be lost, doubled or attached to the wrong drive; an import can fail on a valid source; an upgrade silently repeats heavy work or changes history that was already published. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code. Do not start or connect to any database.
- This is the one yes or no for this repair. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 6f0ba898`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CL-M03-T25

## RESULT REV2-CL-M03-T25
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M03-T25/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M03-T25/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CL-M03-T25 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
