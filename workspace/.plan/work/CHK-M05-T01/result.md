## RESULT CHK-M05-T01
status: done
summary: verdict: corrections-needed. Corrected totals: accepted 15, open 7, proposed exclusions 4 (unchanged; 13 / 9 / 4 only if G wants a receipt file per accepted row, because rows 5 and 15 lack one).
summary: Exception match for the four proposed exclusions: row 9 partly, row 10 exactly, row 12 not at all, row 14 not at all.
summary: The list quotes no code (clean-room pass). All named hub paths exist except one wrong path (C4).
summary: The corrections cover wrong overlap columns for rows (d), (e), 11, 13 and 14, a false allow-list claim in (a), a wrong path in (e), a mislabelled alias table in (b), and receipt gaps in rows 5 and 15. Full table in check.md.
changes: `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/check.md` created.
verification: `test -s .plan/work/CHK-M05-T01/check.md` pass. Hub shas are ancestors of HEAD (`git merge-base --is-ancestor`): pass. Named hub paths and line refs checked at HEAD: pass, one path wrong (C4). Receipt paths exist: pass, except none located for row 15. Verifiers and builds not run (read-only brief).
risks: Rows 5 (f576e79) and 15 (f19224d) are "accepted" on commit-message proof only. The B2 results file shows `changes_needed` on tests and spec before the later fix rounds.
risks: The N1 apply report (basis of rows (c), (f), (g), (h), (i)) shows the strict name gate exited 1 at apply. The Mac build, hosted AppKit tests and screenshots are held, and 16 hosted Swift failures are open. None of these gates was re-run here.
risks: Row (j) paths (NOTICE, .github, most docs/legal) carry no name hit at HEAD, so only G's decision on legal wording and the lock files is open there.
questions_for_g: Rows 12 and 14 have no Conventions exception at all. Rule on each: add a dated allow row, or treat as no-action. Neither file set carries the name at HEAD, so the name gate has nothing to allow; the question is provenance only. Recommendation: no-action for 14, a clean-room review for 12.

### Findings
Corrections C1 to C9 (row, problem, fix) are in `.plan/work/CHK-M05-T01/check.md`.
- C1 (a): the 1.2.0 profile, its generator and the archive note are already covered by frozen-release allow entries in `allow.json`.
- C2 (b): `cli.rs:93` is the charge-cost mode alias table, not a verb or config alias table.
- C3, C5, C6, C7, C8: overlap columns need rewriting per file.
  - (d): M02-T02, M03-T04/T05, M04-T01, M06-T02.
  - (e): M02-T02, M04-T01, M04-T03, M06-T02, M06-T04.
  - 11: M02-T02, M03-T04/T05, M04-T01, and add `source_db_current*`; M07 does not apply.
  - 13: M02-T02, M03-T04/T05, M07-T02, M07-T05; M07 is confirmed, not unconfirmed.
  - 14: add `SourceDeploymentFacts.swift`; M04-T03 and M06-T04 also overlap.
- C4 (e): `HubLifecycleOwnerSupport.swift` is under `TeslatlasHubAppTests/`, not `TeslatlasHubApp/`.
- C9: row 5 should cite `cleanroom/B2/final-run-results-20261013.json`; row 15 is commit-message proof only. The INV cite should read `.plan/work/INV-goal2-parts/`, and the part directories are `part-E2`, `part-K`, `part-M-r2`, `part-S`, `part-V1`, `part-V2` and `part-GUI`.
