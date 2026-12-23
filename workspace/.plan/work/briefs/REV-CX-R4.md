# Brief REV-CX-R4 - two reviews

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show and git diff; do not check out or build. Designs: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md. Read issues with gh issue view N --repo magrathean-uk/tesatlas-hub (read only).
- ISS-B100 (#100): main..task/ISS-B100-b100. Cross-process read pin on the schema 2.2 no-op pair versus cleanup.
- ISS-A3851 (#38, #51): main..task/ISS-A3851-a3851. One shutdown deadline across all stages; background orphan and digest reconciliation after bind.
For each: is the issue fixed as the design requires, and is there a new correctness defect (deadlock, lost write, data deletion, a stop that leaves state unrecoverable, a lock held across await)? Report only P1/P2 defects with file, line and a concrete failure. No style, no new scope. One pass.
Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R4/findings.md: per change, verdict, then findings.
