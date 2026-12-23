# Brief M07-T06 - write the frozen contract for App v7 H1 (M07-T06)

## Context
- Placement: the workspace checkout, in place. Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/`. Hub, read-only: `/Users/owner/dev/source/teslatlas-service/hub` at commit `1a5eeb8` (`main` after M07-T02); record that sha.
- Criteria: the block "### M07-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`; DEC-005 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`: H1 freezes `hub-http-v1@1.3.0` with `hub-sync-v1@1.4.0`, and states that live-collected drives after handover are not delivered under H1; 1.5.0 follows separately.
- Inputs: `.plan/work/M07-T01/decision.md`; the M07-T02 review `.plan/work/REV-M07-T02/result.md`; the hub's `protocol/profiles/**`, `protocol/conformance/**` and `src/api/**` (device tokens, pagination, cursors).

## Task
Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/contract.md` for the App team, with no App code. It covers:
- profile ids and revisions;
- every conformance fixture path the App must pass, with its sha256 at the recorded hub commit;
- per-device token lifetime, grace rotation, self-revoke and logout, each cited from the hub code or profile (file:line);
- pagination and cursor rules;
- what H1 does not deliver (the post-handover gap);
- the change procedure: what needs a new revision and a decision, and how the App detects a revision change.

## Constraints
- Read-only on hub. Quote no code; cite file:line. No source-project name, no secrets.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/contract.md` passes, and every fixture sha256 in it matches `shasum -a 256` at the recorded commit.


## Round 2 (REV-M07-T06 changes-required)
- Findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/findings.md`. Fix F1 to F4 in `contract.md`, verifying each against the cited code at `1a5eeb8` first:
  - F1: `unknown_base_receipt` recovery goes through the 1.4 bootstrap route, not a not-retryable flag (the argument is `no_store`);
  - F2: the discovery rule must not accept a downgrade as a newer minor;
  - F3: the sliding-expiry wording: coalesced writes at the 15-minute threshold, no renewal on grace use, and no client-side expiry arithmetic;
  - F4: a bootstrap 406 does not by itself establish a profile revision change.
- Keep every fixture hash unchanged unless a finding requires otherwise. Record each fix with its contract lines in `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/fix-log.md`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T06

## RESULT M07-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
