# Brief M00-T01 - settle the Goal 2 programme state after M2P-250

## Context
- Criteria: the block "### M00-T01" under "## Acceptance criteria" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`.
- Your working directory is a frozen snapshot of the private workspace repository; `docs/development/MASTER_PLAN.md` is in it (search for M2P-250 and the Goal 2 sections; do not read it whole).
- Passover: `~/Desktop/TESLATLAS-DEV.md` (read only).
- Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (job outdirs with `.pid`, `.done`, `.log` and result JSON files, mostly under `v7/`).
- The lab memory watchdog runs as pid 17633.

## Task
1. List every job the Goal 2 lead owned before M2P-250 (at least the V1 Claude-1 phase 5 run, the Source20 writer and the QD cycle): outdir, recorded pid, `.done` present or not with its exit line, and running or stopped from `ps -o pid,stat,etime -p <recorded pid>`.
2. Record: the V1 phase-5 outcome; where the QD `R/` tree is; what "33/43 gates" counts and where that count comes from; which session or script started and holds the memory watchdog (pid 17633).
3. For anything you cannot settle, one line naming the file or command that would settle it.

## Constraints
- Read-only: create, change, move or delete nothing in the lab, the mirrors or any repository; stop, signal, resume or start no process; no git command that writes.
- Liveness only from recorded pids with `ps -o pid,stat,etime -p`; no `pgrep -f`, no `ps -E`; never print process environments, tokens or credentials.
- At most 25 shell commands; read large files by line range or `rg`, never whole files over 300 lines.

## Done when
- The RESULT block (80 lines max) carries the job table and the four records, with a path for every fact.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M00-T01

## RESULT M00-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
