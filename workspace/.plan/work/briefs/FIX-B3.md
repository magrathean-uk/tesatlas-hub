# FIX-B3 - fix open review findings #85, #86, #114, #115

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` for the project rules (lane label tesatlas-FIX-B3; all rules apply).

Your branch is new, cut from `main` (2012bb8b, pushed), in the public repo magrathean-uk/tesatlas-hub.

## Inputs
- The issues: #85, #86, #114, #115. Read each with `gh issue view N --repo magrathean-uk/tesatlas-hub` (read only: never comment, label or close).
- The triage rows for them in `/Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md` (where and the smallest change).
- Files in scope: collector streaming.rs, owner_supervision.rs, fleet_supervision.rs, storage/db/collector_state.rs, tick.rs.
Do not touch scheduler.rs or readiness.rs (FIX-B2 owns them).

## Task
1. For each issue, confirm the defect on your branch, then make the smallest correct fix with a focused test that fails before and passes after. If an issue is not reproducible or the fix would leave the files in scope, do not fix it: record why in notes.md.
2. Develop with `cargo check` through the lane; keep each file's style; never run `cargo fmt`.
3. One commit per issue, with pathspecs, a conventional message whose body ends with the line `Fixes #N`.
4. Run the named tests and `cargo clippy --locked --all-targets -- -D warnings` through the lane, then the four repository gates.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B3/notes.md`: per issue fixed or not and why, the verify commands with counts.

## Limits
No Tesla traffic, no Keychain call (never run `security`), the installed Hub is not touched, TeslaMate's source is not opened, `docs/legal/` is not edited. No change beyond these issues. No private paths (/Users, /Volumes, .plan) in anything committed.

## Done when
Each issue is fixed and tested or explained, clippy and gates pass, notes are written. End with the RESULT block.
