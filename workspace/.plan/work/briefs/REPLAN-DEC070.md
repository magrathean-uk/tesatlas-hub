# Brief {{TASK_ID}} - re-plan the Hub under DEC-070 (own code, no clean room)

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service`. Hub plan in `.plan/`: `STATE.md`, `master-plan.md`, `ARCHITECTURE.md`, `milestones/M00`..`M08`, `DECISIONS.md` (DEC-070 is G's new rule; read it first), `BACKLOG.md`. App plan in `app/.plan/` only for cross-plan dependencies (App M04 needs the Hub to serve the profile; App M05 is G's phone acceptance).
- Today: V1 accepted (DEC-064); V2 stage A closed and folded into the lab mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b` (DEC-068); stage B continuation 2 is running there (DEC-069). The admission base is hub branch `task/M01-T05-admit-ekms` at 4f98f22. Open M01 tasks: M01-T06 admit, M01-T07 post-admission review and gates, M01-T11, M01-T12 V2 review, M01-T13 retirement of replaced code. M05 holds the per-area independence work (area 12 passed, DEC-063).
- Resources: claude-1..5 (Opus 5.5, Sonnet 5.5, Haiku 5.5), codex and codex2 (gpt-6.1-sol, gpt-6.1-terra). One Mac (M3 Pro, 12 cores, 36 GB) with one shared heavy-build lock today.

## Task
Write `{{WORK_DIR}}/proposal.md` (at most 150 lines), concrete enough to apply directly:
1. The simplified Hub development process under DEC-070: placement, verify, review, the own-code check, and what stops. Keep what protects quality: other-vendor review at a frozen commit, one writer per file set, the token, data and VPS rules.
2. M01 finish line: the fastest safe path from today to V1 and V2 admitted in hub main, as a task list with owners and verify commands; which open tasks to drop or merge (fence audits, CLS, snapshots, the dirty-side framing of M01-T13) and which to keep; what to do with the running stage B session's output.
3. M05 under DEC-070: what remains meaningful (for example a check that no TeslaMate code was copied), its new Definition-of-Done lines, and proposed weights if they change (summing to 100), with the honest effect on the percentage.
4. Parallel lanes: which tasks of M02, M03, M04, M06 and M08 can start now or right after M01-T06, with owners, so up to 4 writers run at once without sharing files; a build-lock plan (for example separate App and Hub lanes at 3 jobs each).
5. Risks and anything that needs G.

## Constraints
- Read-only except `{{WORK_DIR}}/`. No builds and no git writes. Quote no code. Do not open TeslaMate source.

## Done when
- `proposal.md` exists, and the summary gives the M01 finish path in three lines.
