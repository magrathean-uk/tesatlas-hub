# Brief REV-CX-M08-T19 - the one review of the cheaper hand-back publication at 1597da78

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `1597da78` (branch `task/M08-T19-handback-cost`). Review `git diff 650be4f3..1597da78` (four commits; product code in `src/import/source_db/importer/{physical_kept,physical_route}.rs`, `src/import/source_db/{seam,stage}.rs`, `stage/sealed_copy.rs`, `physical_delta_compare.rs`, `physical_delta_pack.rs`, `src/storage/db/physical_v3_admission.rs`, `src/sync/hub_pack/physical_row_scan.rs`, `src/sync/physical_publication.rs`, and tests). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- Why it exists. On the owner's Mac the Hub holds an imported history of about 11.9 million positions. After every service start and every close of a collection window, the hand-back publication verified and rewrote that whole history: 12 to 14 minutes at up to one core, usually to conclude `Published(Unchanged)`. The owner quit the service because of it. The change: (a) a hand-back whose plan would come out unchanged is recognised before the kept stage is opened or copied, and the existing head is served again under the new coverage; (b) a hand-back that does publish verifies the kept stage once and each pack once per run instead of several times. Acceptance: the block "### M08-T19" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`. The writer's notes for you, with the rule and its proof and what each test pins: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/notes.md`; lab figures before and after: `measure.md` beside it; result: `result.md`. An explanation of the code as it was: `/Users/owner/dev/source/teslatlas-service/.plan/work/EXPLAIN-PUBLICATION-COST/notes.md`. Claims to be checked, not trusted.
- Reported executing results at 1597da78: 38 handback tests (7 new), 128 physical_ tests, Clippy with -D warnings, the repository gates; lab runs on synthetic histories of 20 thousand, 200 thousand and one million positions (an unchanged hand-back 8.8 s of CPU before, 0.04 s after, at one million).

## Task
1. The early answer. State the rule from the code: which inputs are recorded with a head, and what is compared at the next hand-back. Is the plan's result really a function of exactly those inputs? Walk through each way the true result could differ while the recorded inputs match: a new drive or charge collected in the window; a drive that closed; a changed, restated or removed source row at the seam; a second car; coverage that changed in a way the plan reads (not only its digest); an import between two hand-backs; a rotation interrupted half-way; the first hand-back after an upgrade from a store without the recorded value. In any of them, can a stale or wrong head be served to the phone, or a needed publication be skipped?
2. Serving the head again under new coverage: what exactly is rebound, in which transaction, and can a crash between the steps leave a head that is served although it was planned for other coverage, or no head at all?
3. Verification once. Which integrity checks and hashes no longer run a second or third time, and is every one of them still run at least once on the bytes that are then used? Can a kept stage or a pack that was damaged after its one check (or a copy that differs from what was checked) now be published? The writer says a copy of a stage already checked in the same run is trusted, and packs whose digest was verified in the run are decoded without a second check: is the thing checked provably the thing used?
4. The reordering the writer names: the kept stage is now opened after the seam transaction, so a damaged stage is refused after the Hub-side rows committed. Is the store consistent and the head refused in that state, and is it reachable before this change as the writer says?
5. While a publication that does write runs, can `/readyz` answer `published_content_unservable` (the upgrade's serving check refuses on that), and for how long?
6. The new tests can fail for the faults they are named for; name any that cannot. Is the lab harness test-only (no production path to it)?

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line and the concrete sequence. Blocking means: the phone can be served stale, wrong or damaged history; a needed publication is skipped; a crash leaves the store without a servable head or with an inconsistent one. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T19/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1597da78`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T19

## RESULT REV-CX-M08-T19
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T19/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T19/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T19 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
