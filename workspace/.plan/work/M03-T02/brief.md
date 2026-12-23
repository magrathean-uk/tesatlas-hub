# Brief M03-T02 - import rehearsal with row parity and B0 measurements

## Context
- Task text: `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`, section "M03-T02" and the Definition of Done line that names its receipt.
- Source: the private PostgreSQL copy prepared by M03-T01. Read `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/source.md` and `receipt.md` (cluster path, port 127.0.0.1:<port>, how to start it). Start it detached if it is not running (the lab's `detach.sh`); leave it running at the end and say so.
- Signed ceilings: `/Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md`, Targets (import CPU, peak footprint, store size, wall time). Read that section only.
- Third start, continuing attempt 2: the release build at 194ab09 exists and the run scripts are ready in `/Volumes/4TB/dev/jobs/teslatlas-service/M03-T02-20261112T0718Z/` (`launch-run.sh N`, `run-one.sh`); the runs were deferred because both host slots were busy with other projects' jobs. Do not rebuild. Other projects keep one host slot and a load of 7 to 9 today, so: raise the load gate in `run-one.sh` from 6 to 9 (this Mac has 12 cores), give `hostload.sh run` `--wait 1800`, and on exit 75 launch again; record the load before and after each run and say in the receipt that these are rehearsal figures under shared load (the formal measurement is M03-T07). Launch each run with `run-job` in a new job folder and wait on its `.done` file; never a sleep loop in your own turn longer than the tool allows. Parity matters most: if time runs short, deliver the cold run and parity before the warm runs.
- Second attempt (history). The first (12 November, hub 5e9eef4) was refused on the source schema; its receipt is `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/receipt.md` and its raw files are in the evidence folder: keep them, put this attempt's raw files in a new subfolder `attempt-2/`, and rewrite the receipt with a short first section on attempt 1 and its cause (fixed by M03-T08, hub 194ab09).
- Hub checkout: `/Users/owner/dev/source/teslatlas-service/hub` at `main` (194ab09). Do not change it, its HEAD or its index. Rule 1 (DEC-070): no TeslaMate source is read, copied or adapted; its database schema is a fair input.

## Task
1. Build the Hub once in release mode from the hub checkout through `scripts/dev/run.sh hub ...` with `scripts/dev/retry-lock.sh` and `scripts/dev/with-heavy-build-lock.sh` in front (`HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, nice 12). Record the sha and the binary's sha256.
2. Run the import from the restored copy into a fresh store: one cold run and three comparable warm runs (same binary, source, store location on the 4TB under a new folder in `$W/jobs/teslatlas-service/M03-T02-<time>/`, similar load). No sudo: if caches cannot be dropped, say in the receipt how "cold" was achieved. For each run record the phases, wall time, CPU time, peak memory footprint (`/usr/bin/time -l`), and store and pack bytes. Record `uptime` before each run; if the 1-minute load is above 9, wait under `run-job` rather than measure. The corpus differs from B0's (more drives and positions): state both sizes beside each ceiling comparison.
3. Per-table row parity between the source and the imported store for every table the import covers. Counts only.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/receipt.md`: the build, the four runs, cold and warm figures separately, the warm median of three, each compared with its signed ceiling (met or missed, by how much), the parity table, and the sha256 and path of each raw file. If the import refuses to start or fails, record the exact refusal code and message and stop; do not patch the product.

## Constraints
- Raw logs and outputs go only to `~/dev/machine/records/teslatlas/hub-evidence/M03-T02/` (mode 0700, parent 0700). The receipt is a redacted attestation: no VINs, addresses, coordinates, names or credentials, in it or in your final message. Never print process environments.
- No Tesla traffic, no VPS access, no TeslaMate-side change. No product code changes. No clippy, no test suites.
- Every long command runs under `run-job` with its job folder on the 4TB outside any repository; never delete or reuse a job folder; leave no job of yours running except the PostgreSQL copy.
- Write files only under `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02`, the evidence folder and your job folder. No commits. UK English, no em dashes.
- Draft the receipt after the cold run and fill it in as runs finish, so a timeout does not lose it. Two failed approaches on one failure: stop, record both.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M03-T02 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700` passes.
- The RESULT gives the sha, the cold figures, the warm median, each ceiling met or missed, parity yes or no, and which storage items of M03-T03 the figures force (or none).


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T02

## RESULT M03-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T02 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
