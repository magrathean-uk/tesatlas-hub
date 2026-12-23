# Brief REV-CX-ISS106 - review of issue #106 (ISS106a, b and c)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Frozen at task/ISS106c-c 4fdd2138; the change is `git diff 836529ed...4fdd2138`. Author notes and briefs: /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md, ISS106b/notes.md, ISS106c/notes.md; design .plan/work/DESIGN-ISS106/design.md. Every lane named in those notes was re-run by the lead (check, clippy, focused filters pass).
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure (inputs or state, then the wrong result). Focus: the fold equals the served lineage exactly; the swap is one transaction that reserves the sequence and keeps the old lineage as a checkpoint; every crash-table row reopens to a complete old or new lineage with one publication; the collector stays up at a full lineage and the early request still publishes.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS106/findings.md with verdict approve or changes required.
