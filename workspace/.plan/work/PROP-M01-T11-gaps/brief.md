# Brief PROP-M01-T11-gaps - ruling proposal for the two open M01-T11 stage A gaps

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/PROP-M01-T11-gaps/`. You advise the coordinator; you write no code and no plan files.
- Stage A result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11/result-a-c1f-coordinator.md`, `notes-a-c1f.md` and `report-a-c1f.json` (keys `gaps`, `ledger.failed_names`, `outside_section_4_edits`, `transitional_seam`). Earlier continuations: `notes-a-c1b.md` to `notes-a-c1e.md`.
- Brief and rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M01-T11.md` (addenda DEC-062 to DEC-067) and `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (DEC-062 to DEC-067).
- Specs and sheet (clean-side inputs): `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/inputs/` (`C10-spec-r11.md`, `C5-spec.md`, `C5-X8-adoption-amendment.md`, `interface-sheet.md`, `unavailable-ledger.json`). The stage A mirror is `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a/hub` (ignore `target/`).
- Clean-room rule (Hub M05): clean-side writers get only the stubbed mirror, the interface sheet and approved inputs; data vectors with provenance are allowed inputs; plan files never quote removed code. Never read `part-V2/v2a/quarantine-L06/`.

## Task
1. G-INVALID-PAIR-VECTOR (CT53, interface sheet line 119): say exactly what the frozen test needs, why two test-time approaches failed, and whether the pre-upgrade envelope format is specified in the inputs well enough for a test-only sealer. Options to weigh: a test-only sealer from the specified format; a coordinator-generated vector with provenance in a new fixture file (the existing vectors file stays byte-identical); a spec or ledger amendment. Recommend one.
2. G-DIAGNOSTIC-INTEGRITY (R68, E-A9; the 12 failing ledger tests in `runtime::diagnostics::tests` and `tests::readiness_cli_tests`): say what the tests expect, which interface already exists (`FleetCredentialInspection.unresolved_refresh` and any recorded scopes), and whether closing them needs new storage. Recommend the narrowest ruling: an interface grant, assignment to stage B, or a ledger amendment with the spec clause.
3. For each, give the exact grant text the coordinator can inline in the stage B brief (files, functions, limits, acceptance), and the risks.

## Constraints
- Read-only. No cargo, no builds, no git writes. Quote no code; cite path:line. Never print secrets.

## Done when
- `/Users/owner/dev/source/teslatlas-service/.plan/work/PROP-M01-T11-gaps/proposal.md` (at most 90 lines) covers items 1 to 3, and the summary gives both recommendations in one line each.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PROP-M01-T11-gaps

## RESULT PROP-M01-T11-gaps
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PROP-M01-T11-gaps/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
