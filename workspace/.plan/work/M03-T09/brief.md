# Brief M03-T09 - Cut the repeated passes in the importer that the CPU targets force

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T09-importer-single-pass`, branched from `main`. Criteria: the block "### M03-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Read /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T03/notes.md first: it holds the profile (code map of the repeats, the finalising CPU sample by owner) and the method of the warm import run; baseline figures are in /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/receipt.md (warm median 791 s wall, 380 s user, 120 s sys, 553 MiB). The M03-T03 branch (storage, d4931a6) is not in your base and touches other files. Order: largest sampled cost first (stage encode and double serialisation, then the repeated stage and spool integrity checks and digests, then the second source read only if provably identical). Never weaken a check at admission, publication or verification of published artefacts; if you cannot prove the bytes are unchanged between two checks, keep both and say so. Hard stop: your run must end before 12:00 GMT today (machine maintenance): check date -u, commit each item with explicit pathspecs as soon as its focused test passes, start the one warm import no later than 11:15 GMT, and return partial naming what is left rather than overrun. The machine is under heavy shared load (load 21 on 12 cores at 10:00 GMT): record the load beside every figure and do not wait for quiet. cargo check --locked --tests while working; the task verify once; no full suite, no clippy. HEAVY_BUILD_SLOT=hub; two other Hub writers share the machine, so on exit 75 wait and retry, and a verify that dies on a lock wait or timeout is rerun once, then reported as deferred, never repaired. Long runs under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/, waiting on .done; none left running; the PostgreSQL copy on 127.0.0.1:<port> stays up; raw evidence only under ~/dev/machine/records/teslatlas/hub-evidence/M03-T09/ (mode 0700), figures only in notes (no VINs, addresses, coordinates or names). Own code only (DEC-070): no TeslaMate source is opened. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T09

## RESULT M03-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
