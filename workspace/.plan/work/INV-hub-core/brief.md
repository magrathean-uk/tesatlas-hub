# Brief INV-hub-core - read-only inventory of one slice

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: readonly (detached worktree; read-only by contract).
- Slice: hub: Cargo workspace members, binaries, storage and integrations
- Hints: hub is the OSS Cargo workspace, its own git repo at /Users/owner/dev/source/teslatlas-service/hub (main@734fc0a); read it there by absolute path. List workspace members and what each is for, binaries and services, storage (PostgreSQL, SQLite or other), external integrations (Tesla Fleet API, TeslaMate read-only access, MQTT or others), feature flags, and per crate the src line count (wc -l) and TODO, FIXME, todo!() and unimplemented!() counts. Describe, never quote code lines (plan files may later reach clean-room writers). Read-only; no builds; no network services, VPS, vehicles, TeslaMate or 1Password.
- `.plan/` holds the plan state; skip `.plan/work/` and `.plan/archive/` unless the slice names them.
- Paths below are relative to your working directory.

## Task
Inventory this slice only and report what is really there. Every fact carries a path (`path` or `path:line`). Group the findings under:
1. exists - files, modules, scripts and configs that belong to the slice
2. works - claims you confirmed by reading code or running a cheap command (name the command)
3. broken - failing commands, referenced files that are missing, obvious defects
4. dead candidates - code or files with no references (give the rg evidence), stale directories, abandoned TODOs
5. contradictions - docs, comments or old plans that disagree with the code
6. open questions - what you could not settle and which file or command would settle it

## Constraints
- Read-only: never edit, create, move or delete repository files, except notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-core/`; no git command that writes (commit, checkout, switch, stash, reset, add).
- At most 15 shell commands. Prefer `rg`, `git log --oneline`, `ls` and `wc -l` over reading whole files.
- Never read a file over 400 lines in full: read its head, a line range, or rg for symbols.
- Facts only. Mark anything inferred as "inferred". No recommendations beyond the open questions.
- No dependency installs, servers, full builds or full test suites.
- Stay inside the slice; note a neighbouring area in one line under open questions.

## Done when
- The six groups appear in order under `### Findings`, an empty group written as "none".
- Every fact has a path; every works claim names the command run or the file read.
- The RESULT block is at most 80 lines; anything longer is in `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-core/notes.md` and referenced.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INV-hub-core

## RESULT INV-hub-core
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-hub-core/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
