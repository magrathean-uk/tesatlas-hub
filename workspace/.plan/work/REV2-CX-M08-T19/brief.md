# Brief REV2-CX-M08-T19 - the one yes or no after the repair of the cheaper hand-back publication

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `ac951d81` (branch `task/M08-T19-handback-cost`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your first review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T19/findings.md` (reviewed 1597da78; changes required: B1, B2, S1 to S5, notes N1 to N3). The lead's rulings on it: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/repair.md`. Between 1597da78 and 68a3ef20 the lead only merged main and reworded one comment. The repair is `git diff 68a3ef20..ac951d81` (six commits: 6cf9abeb B1, c19cb0ec B2, ba5f1a33 S2, 695ed7c4 S5, 6bcc29ad and ac951d81 small fixes; 16 files). The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/notes.md` (section 7 lists the checks a writing publication still makes), the lab figures: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/measure.md`.
- Rulings you judge against. B1: the one full integrity check of a run is made on the database the emission reads (the planned working stage, after its last write); no flag is carried from one file to another. B2: a pack that is decoded for the comparison or for context is authenticated in the same read, over the very bytes that are decoded. S2: the tests count at the real boundaries. S5: a failed preparation of the month's map keeps its retry on the early path, running the preparation alone. S1: no further removal; the remaining repeated checks are listed for a later design task. S3 and S4 are other tasks and not part of this change.
- Reported executing results at ac951d81: lib tests for `handback`, `physical_`, `seam`, `stage::`, `prepared_map`: 275 passed, none failed; Clippy with -D warnings; the four repository gates; the lab run at three sizes.

## Task
Judge only the repair against the first review and the rulings. Answer yes or no.
1. B1: is the check now made on the object that is consumed, after its last write, on every path that emits packs? Can the new test fail for the fault it names? Does the copy of the kept stage rest on anything other than its recorded logical digest and the check of the copy?
2. B2: is every pack that the comparison or the context copy decodes authenticated over the bytes of that same read, before any row of it is used? Is there a caller of the old reader left? The writer states one remaining place of the same pattern: candidate admission decodes each new pack a second time without checking that read against its digest (`src/sync/hub_pack/compression.rs:24`, then `:32-58`), and left it for a later task. Is that decode on a path where different bytes at the second read could change what is published or admitted? If yes, it is blocking here; if it only repeats a read of a pack this process has just written and verified, say so.
3. S5: on the early path with the preparation record missing, is the preparation run alone and can it leave the head, the recorded inputs or the next run's early answer wrong when it fails again or is interrupted? The writer says this path still copies and plans the kept stage: does that planning touch anything a plain early answer must not touch?
4. S2: do the counters sit at the real boundaries, and do the tests named for "exactly once" and for the damaged pack fail for their faults?
5. Did the repair change anything outside the rulings: the early answer's rule itself, the rebinding, what a published head contains, how the phone reads it, the schema?

Blocking means: a ruling is not met; the repair introduced a way to publish or admit rows that were not verified, or to lose the retry or the early answer's soundness. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T19/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: ac951d81`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M08-T19

## RESULT REV2-CX-M08-T19
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T19/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T19/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M08-T19 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
