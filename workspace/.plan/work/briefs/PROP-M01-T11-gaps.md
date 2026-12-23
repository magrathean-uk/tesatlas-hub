# Brief {{TASK_ID}} - ruling proposal for the two open M01-T11 stage A gaps

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service`, read-only except `{{WORK_DIR}}/`. You advise the coordinator; you write no code and no plan files.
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
- `{{WORK_DIR}}/proposal.md` (at most 90 lines) covers items 1 to 3, and the summary gives both recommendations in one line each.
