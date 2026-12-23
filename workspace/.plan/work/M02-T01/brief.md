# Brief M02-T01 - design sheet round 2 (token guard and collection windows)

## Context
- Round 1 brief: `.plan/work/briefs/M02-T01.md`. Read it; its Context, Task and Constraints still apply.
- Your round-1 sheet: `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/design.md` (sha256 cd587d7f). Revise it in place.
- Review to address: `.plan/work/REV-M02-T01/result.md` (Codex, changes-required). Fix every finding, or answer it with `path:line` evidence.

## Manager rulings
These are final for this round.
1. One collector across this Mac and the macOS 13 guest:
   - Window grants are signed and name exactly one host.
   - A single issuer on this Mac signs them and refuses any grant that overlaps a recorded grant.
   - Each Hub verifies the signature and its own host identity before any Tesla traffic, and refuses otherwise.
   - There is no live cross-host lease. The M08-T03 guest window gets its own grant.
   - Specify the issuer key custody (1Password through op-cached, or the login keychain; never in a repository or the lab), the grant format, the issuer ledger and every fail-closed case.
2. Approver: a grant must carry approver G and match the issuer's ledger entry. Any other approver fails.
3. Pending G's ruling, design for "no Tesla traffic outside a window". Setup vehicle discovery, Fleet setup, telemetry configuration and the Hub's own token refresh all need an open window. Add a short section saying exactly what would change if G allows own-token refresh outside windows.
4. Your three risks: the reviewer's fixes stand.
   - CLI refusals are proven at the binary boundary. Parsing and admission move into library modules that the binary calls, and you propose a bin-level acceptance command for the DoD.
   - T05 adds `docs/releases/release-notes-v1.0.0-beta.1.md`.
   - A new macOS task, T08, removes source-key extraction, transport, files and UI. It keeps guided and manual history import working without the source key, and it lands before T06.
5. Split: every change the sheet requires gets exactly one owner among T02, T03, T04, T05 and T08, with disjoint file lists. That includes `src/application/main/control.rs`, `source_check.rs`, `macos_service.rs`, `src/lib.rs`, `src/application/main.rs`, `src/storage/db.rs`, `provenance-manifest.json`, collection setup, credential recovery and export, and backup creation and restore admission. If one task's file set grows too large, propose a further task with its own disjoint files.
6. `window_resume`: assert row-level handback (no gap or duplicate) for drives, charges and positions that cross either window edge. Alternatively, move that assertion to M03-T04 and say so; I will rule on the DoD wording.

## Task
1. Revise design.md (350 lines max).
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/review-r1-answers.md`: one line per review finding, either "fixed at design.md:line" or answered with evidence.

## Constraints
- As round 1: read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/`, no builds, no code quoted, facts carry `path:line`, inference marked "inferred".

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/design.md && test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/review-r1-answers.md` passes.
- The RESULT block lists the final split (task, owner role, file count) and any question only G can answer.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T01

## RESULT M02-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
