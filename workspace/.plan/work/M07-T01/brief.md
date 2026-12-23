# Brief M07-T01 - decide and record the served profile set

## Context
- Working directory: the private workspace checkout, in place. The Hub source is the `hub/` checkout inside it (public repository; read only).
- Criteria: the block "### M07-T01" under "## Acceptance criteria" in `.plan/milestones/M07-clients.md`.
- Ruling to apply: DEC-003 in `.plan/DECISIONS.md` (hub-http-v1 1.3.0 with hub-sync-v1 1.4.0 for App v7; 1.5.0 only if 1.4.0 is shown to retransfer unchanged history).
- Starting evidence named by the criteria: `hub/src/api/server.rs:101`, `hub/src/api/server/hub_sync_v1.rs:11`, and the profile documents and their status fields under `hub/protocol/`.
- Module rows and interfaces: `.plan/ARCHITECTURE.md`.
- Review to address first: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T01/result.md. When it is a file, correct `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` for every refuted or unclear claim (or answer it with `path:line` evidence), and set out the reviewer's alternative recommendation next to yours, each with its consequence for App v7 and the Hub plan, so G can choose.

## Task
1. For each of hub-http-v1 1.2.0 and 1.3.0 and hub-sync-v1 1.3.0, 1.4.0 and 1.5.0, state served, candidate or retired, each with `path:line` evidence (router mounts, version negotiation or constants, profile status fields, compatibility records, tests).
2. Test the DEC-003 condition: does a hub-sync-v1 1.4.0 client that pulls again after its cursor receive unchanged history again? Answer yes, no or unknown, with `path:line` evidence.
3. List every stale or contradictory profile claim you meet (docs, SDK, Home Assistant compatibility record, profile files) as input for M07-T02 and M07-T03; do not fix any.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` (150 lines max): the status table, the DEC-003 answer, the stale-claims list and a proposed DECISIONS.md entry DEC-005 (decision, options, why, consequences, approver) for the orchestrator to record.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/`. No git command that writes; no builds, servers or test suites; only cheap commands (`rg`, `ls`, `git log`, `git show`).
- Cite `path:line`; never paste code into plan files. Never print secrets, tokens or credentials; do not open `.env` files.
- Facts carry evidence; mark anything inferred as "inferred".

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` passes and the file covers all five profile versions, the DEC-003 answer and the proposed entry.
- The RESULT block (60 lines max) summarises the status table and the DEC-003 answer and lists decision.md under changes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T01

## RESULT M07-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
