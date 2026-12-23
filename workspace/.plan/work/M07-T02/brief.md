# Brief M07-T02 - apply the DEC-005 profile statuses and fix the stale profile claims (M07-T02)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub` (hub, public). You work in the task worktree on `task/M07-T02-profile-statuses`.
- Criteria: the block "### M07-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`. Ruling: DEC-005 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (G, 9 November 2026).
- Input: `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md`. Section 1 gives the status verdicts. Section 3 lists the stale and contradictory claims: fix items 1 to 9 and 11 to 13 here; item 10 belongs to M07-T03 (Home Assistant).
- Served: `hub-http-v1@1.3.0`, `hub-sync-v1@1.3.0`, `hub-sync-v1@1.4.0`. Retired as advertised revision: `hub-http-v1@1.2.0`, whose keys stay as 1.3.0 aliases. Candidate, not served: `hub-sync-v1@1.5.0`.
- Item 3 (the signing-keys mismatch) must be fixed here, because M07-T06 freezes H1 on these profiles. If the fix needs a server behaviour change beyond the listed files, stop and report it with the evidence.
- Codex sandbox: do not run cargo, because the merge builds and tests outside the sandbox. Do not call `nice`.

## Task
1. Set every profile `status` field, discovery constant, selector and protocol doc to the section 1 verdicts.
2. Fix section 3 items 1 to 9 and 11 to 13, including the stale 1.2.0 comments and the "Not implemented" line.
3. Rebuild generated profiles with the protocol tools only. Never edit a published frozen revision's bytes. A frozen profile with a wrong claim is recorded in your notes, not edited.
4. Run `cd protocol && tools/check`.

## Constraints
- Files: `protocol/**`, `src/api/public_query.rs`, `src/api/server.rs`, `src/api/server/hub_sync_v1.rs` and `docs/development/v7/hub-http-v1-profile.md` only.
- No source-project name anywhere (`python3 scripts/verify-name-policy.py --strict` must still pass). Never print secrets.

## Done when
- `cd protocol && tools/check` passes, and the name policy, layout and provenance verifiers pass.
- The RESULT maps each section-3 item (1 to 9, 11 to 13) to its fix (file:line) or to a recorded reason.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T02

## RESULT M07-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M07-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): the workspace-write sandbox cannot write this worktree's git metadata, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M07-T02-profile-statuses with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.
