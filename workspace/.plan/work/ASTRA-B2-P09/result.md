## RESULT ASTRA-B2-P09
status: done
summary: Second reading of Part 09 is written to the brief's file: a verdict for each of the 4 pull requests, a disposition for each of the 4 issues, a draft for each of the 3 questions, and the PROOFS block. On main at bc911e27 only two test files changed under src since 0746980d, so every defect is still present on main. #82 fixes the same defect as #87 from Part 10, and #87 is the better fix, so #82 is declined. #62 needs one change so it does not hold the database open while it hashes every current pack.
changes: ../.plan/work/ASTRA-INTAKE/b2/part-09.md (new); .plan/work/ASTRA-B2-P09/progress.md
verification: none (the brief makes this read-only; each proof was read as code, and the lead runs them on the Mac)
risks: #91 depends on every journal entry matching the stored row it records; I checked a sample of the writers and the compactor already relies on this, but I did not check all of them. #62 must land with the change, or it holds the database open while every current pack is hashed during a publication, so the write-ahead log grows. #98's urgency depends on how the phone recovers after a 404, which nobody has checked yet.
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
| --- | --- | --- | --- |
| #91 | medium | land | A live update showed the newest stored value instead of the value at the revisions it claimed; the fix reuses the compactor's existing builder and is cheaper (one database read per change removed). |
| #62 | medium | land-with-change | The physical head and its pack list were read at two different moments; the one-snapshot read is right, but add `drop(transaction)` after `pack_rows` (PR head src/storage/db/physical_v3_admission.rs:1108-1127), before the per-pack stat and hash loop. |
| #82 | medium | decline | Duplicate of #87 (P10-F03), which also hashes packs after releasing the snapshot; hard textual collision with #87. |
| #95 | low | land | First-publication cleanup treated two missing snapshot IDs as a match and kept interrupted temporary files; one-line guard. |
Collisions: only #95 touches a Fleet file (its test file, in different places, so the merge is clean). #62 and #94 share files in different places (clean). #91 should land before any fix for issue #53.
Issues:
- #98: real, medium. Fix before 1.0, inside the storage design's retention task (item 4), within the bounded-grace rule already given for Part 09.
- #99: real by reading the code, medium. Fix before 1.0; the change goes in the same place as #57 in src/import/source_db/importer/physical_route.rs.
- #100: real, low. Backlog, together with design item 6 (the no-op reuse task). Also check src/storage/db/import_finalization.rs:1794, which passes no snapshot to keep.
- #109: real and shown by the part's test, low. Backlog, under the same bounded grace as #98.
Questions: none needs the owner (no privacy, scope or user wording); the drafts are rules the lead sets.
- 100,000-point drives keep the local-rendering fallback.
- Reusing verified content on an expired-checkpoint rebase belongs to storage design items 4 and 8.
- How the phone recovers after a 404 goes to the App writer, and the answer is recorded on #98.
