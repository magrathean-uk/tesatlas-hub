# Brief M06-T09 - Restore regenerates the cursor key and re-signs sync state without the old host's key export

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T09-restore-regenerates-cursor-key`, branched from `task/M06-T08-encrypted-restore-commands`. Criteria: the block "### M06-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Your base is the M06-T08 branch at 21edb34 (the shipped backup, verify-backup and restore-data commands now use the encrypted bundle; read /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T08/result.md and notes.md), itself on the sign-in integration branch. Read finding 3 of /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/result.md (paths and lines) and the frozen Backups row of 8 October 2026 in /Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md ('TLS identity, cursor key and all bearers are regenerated and every client re-pairs'). The block's line 'after M03-T10 has landed' no longer applies (that task was superseded); a later import-seam task will also touch src/runtime/operator/authority.rs, so keep your change there small and local. First confirm or refute the finding with a failing test (restore of a store with signed sync history onto a fresh data directory, then start-up); if refuted, stop and report with evidence. Before coding, write in your notes in ten lines what exactly must be regenerated, rebuilt or re-signed, in which order and in which transaction, what a client that paired before the backup sees afterwards (it must be refused and must re-pair; it must never get data under an old credential or cursor), and what happens if the restore is interrupted half way. History rows and pack contents must be unchanged; if re-signing changes any published identity a client relies on beyond re-pairing, name it. Do not change the bundle format, the member cap (M06-T10) or retention and admission (M06-T11). Tests use small fixtures and temp directories; no real backup destination, no Tesla traffic. Bulk testing (DEC-081): cargo check --locked --tests while working, the task verify once, no full suite, no clippy. Heavy slot for today (DEC-093): export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1 before hostload.sh run --strict --wait 3600; HEAVY_BUILD_SLOT=hub; umask 022; a verify that dies on a lock wait or timeout is rerun once, then reported as deferred. Long runs under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/. Hard stop: your run must end before 15:40 GMT today (machine maintenance at 16:00): check date -u, commit with explicit pathspecs as each part lands, never amend, and return partial naming what is left rather than overrun. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T09

## RESULT M06-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M06-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
