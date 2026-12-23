## RESULT ASTRA-B2-P10
status: done
summary: All four Part 10 pull requests are land, with proofs in the PROOFS block. Part 10's code has not changed between 0746980d and main, so every defect is still on main. #87 and #82 (Part 09) fix the same lineage-read race and edit the same lines; land #87, because #82 keeps the database read open while it hashes the packs. No pull request touches a Fleet file, and the other overlaps (#94 with #62, #87 with #95) merge cleanly. The lead already answered both owner questions in replies-given.md; they are rules the lead sets, not owner decisions.
changes: ~/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/part-10.md (new); hub/.plan/work/ASTRA-B2-P10/progress.md
verification: none (read-only review; git and gh reads only, no builds or tests)
risks: #58 adds work to every uncached /readyz check, growing with the number of current physical packs, so time it on an owner-sized store; #78 makes startup refuse a delta scratch file with an unsafe owner or mode, as it already does for the other scratch names; Devin left one flag on #87 that is not visible on GitHub
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
| --- | --- | --- | --- |
| #58 | high | land | Readiness never checks the current physical head's packs; the fix adds a file-size check for them, read from one catalogue snapshot |
| #78 | medium | land | Scratch files left by an interrupted changed-set build are never removed; the existing startup sweep, which runs under the publication lock, now matches their exact names |
| #87 | medium | land | The lineage read can mix two catalogue states; the fix reads them in one snapshot and hashes after releasing it. Duplicate of #82: land #87 |
| #94 | medium | land | An uncertain rotation commit can delete a changed-set pack the catalogue still lists; the fix checks the catalogue before deleting |

Issues:
- #51: should be low, not medium. Fix before 1.0 inside the planned pack census and reclamation task: report orphaned files, no hashing at startup.
- #52: low. Backlog, next to the design's byte-integrity task.
- #53: medium is right. Fix before 1.0, after measuring peak memory with a synthetic backlog.

Owner questions:
- Damaged optional or retained pack: does not block startup; it is reported and only the affected content is refused.
- Orphaned final pack files: restart reports them, and only the census task removes them.
