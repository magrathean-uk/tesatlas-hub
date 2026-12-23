# Brief M01-T07 - Integrate the M01 stack with hub main and close its gates

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M01-T07-stack-integration`, branched from `task/M01-T06-admit-v1v2`. Criteria: the block "### M01-T07" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds: develop with `cargo check --locked`; run the block's focused tests before reporting. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: You do part (a) and the gates of (d) of the block; the review (c) runs separately (DEC-078). Steps: 1. git merge --no-ff main (a merge commit, never a rebase). Three files conflict, all lists that both sides extended: .gitleaksignore, scripts/name-policy/allow.json, scripts/name-policy/pins.json. Resolve by union: keep every entry of both sides, valid JSON, no duplicates. Main brought the imported packages home-assistant/, edge/, sdk-swift/, viewer/ (DEC-074); do not edit inside them. 2. Classify every unclassified tracked file in provenance-manifest.json (for example tests/delivery_restart.rs). 3. Run the block's gates and make them pass: cargo check --locked, cargo test --locked --lib, layout, provenance, strict name policy, own-code, and the V1 Legacy and Collector repeat selections once (DEC-064). 4. gitleaks git --no-banner --redact --log-opts='--full-history HEAD' . must report no leaks: add an exact fingerprint to .gitleaksignore only after confirming the flagged value is a synthetic fixture or a digest; never print a flagged value; anything that looks real is reported, not ignored. Not yours: clippy cleanup, the bin-suite failure in n1_cli_report_tests (M02-T02 owns it), and any file under src/auth, src/runtime or src/application beyond what a failing gate forces. Use HEAVY_BUILD_SLOT=hub for cargo; on exit 75 wait and retry. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T07

## RESULT M01-T07
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M01-T07/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
