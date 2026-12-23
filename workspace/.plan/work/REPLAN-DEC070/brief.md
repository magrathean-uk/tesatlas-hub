# Brief REPLAN-DEC070 - re-plan the Hub under DEC-070 (own code, no clean room)

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service`. Hub plan in `.plan/`: `STATE.md`, `master-plan.md`, `ARCHITECTURE.md`, `milestones/M00`..`M08`, `DECISIONS.md` (DEC-070 is G's new rule; read it first), `BACKLOG.md`. App plan in `app/.plan/` only for cross-plan dependencies (App M04 needs the Hub to serve the profile; App M05 is G's phone acceptance).
- Today: V1 accepted (DEC-064); V2 stage A closed and folded into the lab mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b` (DEC-068); stage B continuation 2 is running there (DEC-069). The admission base is hub branch `task/M01-T05-admit-ekms` at 4f98f22. Open M01 tasks: M01-T06 admit, M01-T07 post-admission review and gates, M01-T11, M01-T12 V2 review, M01-T13 retirement of replaced code. M05 holds the per-area independence work (area 12 passed, DEC-063).
- Resources: claude-1..5 (Opus 5.5, Sonnet 5.5, Haiku 5.5), codex and codex2 (gpt-6.1-sol, gpt-6.1-terra). One Mac (M3 Pro, 12 cores, 36 GB) with one shared heavy-build lock today.

## Task
Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REPLAN-DEC070/proposal.md` (at most 150 lines), concrete enough to apply directly:
1. The simplified Hub development process under DEC-070: placement, verify, review, the own-code check, and what stops. Keep what protects quality: other-vendor review at a frozen commit, one writer per file set, the token, data and VPS rules.
2. M01 finish line: the fastest safe path from today to V1 and V2 admitted in hub main, as a task list with owners and verify commands; which open tasks to drop or merge (fence audits, CLS, snapshots, the dirty-side framing of M01-T13) and which to keep; what to do with the running stage B session's output.
3. M05 under DEC-070: what remains meaningful (for example a check that no TeslaMate code was copied), its new Definition-of-Done lines, and proposed weights if they change (summing to 100), with the honest effect on the percentage.
4. Parallel lanes: which tasks of M02, M03, M04, M06 and M08 can start now or right after M01-T06, with owners, so up to 4 writers run at once without sharing files; a build-lock plan (for example separate App and Hub lanes at 3 jobs each).
5. Risks and anything that needs G.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REPLAN-DEC070/`. No builds and no git writes. Quote no code. Do not open TeslaMate source.

## Done when
- `proposal.md` exists, and the summary gives the M01 finish path in three lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPLAN-DEC070

## RESULT REPLAN-DEC070
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REPLAN-DEC070/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
