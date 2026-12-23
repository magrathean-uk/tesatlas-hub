# FIX-B4 - fix open review findings #13, #26, #101, #102

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` for the project rules (lane label tesatlas-FIX-B4; all rules apply).

Your branch is new, cut from `main` (2012bb8b, pushed), in the public repo magrathean-uk/tesatlas-hub.

## Inputs
- The issues: #13, #26, #101, #102. Read each with `gh issue view N --repo magrathean-uk/tesatlas-hub` (read only: never comment, label or close).
- The triage rows for them in `/Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md` (where and the smallest change).
- Files in scope: lifecycle/drive_and_charge.rs, collector/projection.rs, observation_persistence.rs, collection_coverage.rs, application/main/dispatch.rs.
Open PR #92 overlaps #101: read it for context only; the lead closes it.

## Task
1. For each issue, confirm the defect on your branch, then make the smallest correct fix with a focused test that fails before and passes after. If an issue is not reproducible or the fix would leave the files in scope, do not fix it: record why in notes.md.
2. Develop with `cargo check` through the lane; keep each file's style; never run `cargo fmt`.
3. One commit per issue, with pathspecs, a conventional message whose body ends with the line `Fixes #N`.
4. Run the named tests and `cargo clippy --locked --all-targets -- -D warnings` through the lane, then the four repository gates.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B4/notes.md`: per issue fixed or not and why, the verify commands with counts.

## Limits
No Tesla traffic, no Keychain call (never run `security`), the installed Hub is not touched, TeslaMate's source is not opened, `docs/legal/` is not edited. No change beyond these issues. No private paths (/Users, /Volumes, .plan) in anything committed.

## Done when
Each issue is fixed and tested or explained, clippy and gates pass, notes are written. End with the RESULT block.
