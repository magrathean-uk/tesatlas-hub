# Brief M07-T05 - invalidate prepared results on correction, deletion and restore (M07-T05)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub` (hub, public). You work in the task worktree on `task/M07-T05-prepared-invalidation`.
- Criteria: the block "### M07-T05" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`, and its milestone's Goal and Definition of Done. Served profiles per DEC-005 (`hub-sync-v1@1.3.0` and `1.4.0`).
- Also fix item 13 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` section 3: `docs/development/v7/live-sync-wire.md:12` and `:20` cite `src/api/server/hub_sync_v1.rs:838` for the `base + 1` rule; it is now `:851`.
- Codex sandbox: do not run cargo or `nice`, and use network only for loopback. The merge builds and runs `cargo test --locked --lib journey6_invalidation` outside the sandbox, so write the test and the code so that it compiles. Read compiler-relevant code carefully, because you get no compile feedback.

## Task
1. A correction or deletion of stored data invalidates every prepared result that used the changed data, and a restore-generation change invalidates all of them. Clients receive data and invalidations so that they apply both before matching. Stay within the served 1.3.0 and 1.4.0 wire contracts; if the contract cannot carry an invalidation, stop and report rather than changing a published profile.
2. Add the test `journey6_invalidation` (a lib test module or function under that name) covering correction, deletion and restore-generation change, and the client-side apply-before-match order.
3. Fix item 13.

## Constraints
- Files: `src/sync/**` and `docs/development/v7/live-sync-wire.md`. No source-project name and no secrets.

## Done when
- The code and test are complete, so that the merge's `cargo test --locked --lib journey6_invalidation` can pass. The RESULT names the invalidation points (file:line) and the test cases.


## Round 2 (REV-M07-T05 changes-required)
- Review notes: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T05/notes.md`. Your branch is rebased on `main` at `f2ac451`. Outside the sandbox the coordinator ran `cargo test --locked --lib journey6_invalidation`: 3 passed.
- F1 (required): while a vehicle is in blocked rotation, the prepared-receipt route now answers 503 instead of 404. In `bound_public_head`, map `StoreError::PhysicalV3SecondHeadUnsupported(_)` to `Ok(None)` so that the route answers 404 again, as the 1.3.0 profile's `prepared_artifact_id_rule.unavailable` requires. Add a `journey6_invalidation` case asserting 404 for a prepared receipt while blocked.
- Note F2: in `docs/development/v7/live-sync-wire.md:23`, state that the generation guard is defensive, because no production path changes the source generation today. Name your own test that passed on the pre-fix code as a regression guard, not a proof of the fix.
- Same constraints as round 1; no cargo in the sandbox.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T05

## RESULT M07-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M07-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): the workspace-write sandbox cannot write this worktree's git metadata, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M07-T05-prepared-invalidation with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.
