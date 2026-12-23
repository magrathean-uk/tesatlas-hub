## RESULT M05-T01
status: done
summary: C1 to C9 applied to gap-list.md exactly as check.md states, with the consistency edits listed under Findings.
summary: Exception-match notes added to rows 9 (partial), 10 (exact), 12 (none) and 14 (none).
summary: Totals unchanged: 15 accepted, 7 open, 4 proposed exclusions. Rows 5 and 15 stay accepted but are flagged as proof-limited.
summary: Each correction was checked against the hub, allow.json and lab paths before writing; all held.
changes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md` (edited); `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/notes.md` (round-2 section appended).
verification: `test -s gap-list.md` pass (79 lines); no em-dashes in gap-list.md pass; 21 exact-match replacements, each asserted to match once, pass; allow.json entries (5, 4, 1), cli.rs:93, the three macOS test files, SourceDeploymentFacts.swift and the B2 results file all exist, pass. No builds, hub or lab writes.
risks: Rows 5 (f576e79) and 15 (f19224d) are accepted on commit-message proof only; a receipt-per-row rule would move both to open (13 / 9 / 4).
risks: `reader/binary_rows.rs` is listed in both row 10 (SQL) and row 12 (Rust mapping). Not in C1 to C9, so not changed; check.md section 5 says it belongs with row 10.
risks: The SessionStart hook reported a clean-development lifecycle registration failure. Per the brief I did not run `clean-development doctor`; G to decide.
questions_for_g: Rows 12 and 14 have no Conventions exception. Recommendation: no action for 14; a clean-room provenance review for 12. Add a dated allow row only if G wants the rows closed rather than reviewed.
questions_for_g: Should rows 5 and 15 need a receipt file to count as accepted? If yes, totals become 13 / 9 / 4.

### Findings
Applied corrections, with the gap-list.md line changed:
- C1 (row a, the 1.2.0 profile and generator): line 21. Now covered by frozen-release entries in `allow.json`; nothing open.
- C2 (row b): line 22. `cli.rs:93` is the charge-cost alias table, empty; no verb or config alias exists. Still open.
- C3 (overlap, row d): line 62. Now M02-T02, M03-T04/T05, M04-T01, M06-T02.
- C4 (row e path): line 25 (paths in gap table) and line 63 (overlap table). `HubLifecycleOwnerSupport.swift` is under `macos/TeslatlasHubApp/TeslatlasHubAppTests/`; the test-file hits are listed.
- C5 (overlap, row e): line 63. Now M02-T02, M04-T01, M04-T03, M06-T02, M06-T04.
- C6 (row 11): line 41 (added `source_db_current.rs` and `source_db_current/`). Overlap cell at line 66 is now M02-T02, M03-T04/T05, M04-T01, with M07 dropped. The new paths are also added to the overlap paths column on line 66; this goes slightly beyond C6's wording but matches its intent.
- C7 (overlap, row 13): line 67. Now M02-T02, M03-T04/T05, M07-T02, M07-T05.
- C8 (row 14): line 44. Added `SourceDeploymentFacts.swift` (14 lines), overlap with M04-T03 and M06-T04, and reworded the 6-hit claim as the compose label key.
- C9 (row 5 receipt): line 35. Now cites `cleanroom/B2/final-run-results-20261013.json`; final state rests on the f576e79 commit message.
- C9 (row 15 receipt): line 45. Now "commit-message proof only", with the check, clippy and 287 + 104 test counts.
- C9 (row 8 and row e INV cite): lines 38 and 25. Now `.plan/work/INV-goal2-parts/` with the `part-E2`, `part-K`, `part-M-r2`, `part-S`, `part-V1` and `part-V2` directory names.

Consistency edit beyond the literal C1 to C9 text: line 77 (Unconfirmed items) reworded, since the B2 results file is now cited and no longer "not opened".

Exception-match notes: line 39 (row 9, partial), line 40 (row 10, exact), line 42 (row 12, none), line 44 (row 14, none).

Rollback: `gap-list-r1.md` in the same directory is the round-1 text (identical to the pre-edit file).
