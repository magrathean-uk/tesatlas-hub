# Brief M07-T04 - run the TypeScript SDK against the served profiles (M07-T04)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub` (hub, public). You work in the task worktree on `task/M07-T04-sdk-served-profiles`. Only `sdk-typescript/**`.
- Criteria: the block "### M07-T04" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`; DEC-005 (served `hub-http-v1@1.3.0`, `hub-sync-v1@1.3.0` and `1.4.0`). M07-T02 changed the profiles at hub `1a5eeb8`, so fixture drift may show.
- Also fix item 9 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` section 3: `sdk-typescript/src/hub/client.ts:1084` and `:1090` cite `hub-http-v1@1.2.0` rules in a 1.3.0 client. Confirm the rules are unchanged in 1.3.0 and update the citations.
- Codex sandbox: do not call `nice`. Network only for locked dependency installs (`npm ci`) and loopback tests; no other fetches.

## Task
1. Run `cd sdk-typescript && npm run protocol:check && npm run build && npm run typecheck && npm test` (DEC-015: build before typecheck and test). Fix any drift in the SDK only; never edit `protocol/**`.
2. Fix item 9.

## Done when
- That command passes, and the RESULT lists each drift fixed and the item-9 change.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T04

## RESULT M07-T04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M07-T04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
