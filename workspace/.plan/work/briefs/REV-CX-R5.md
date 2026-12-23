# Brief REV-CX-R5 - four reviews (one pass each)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show and git diff; do not check out or build. Read issues with gh issue view N --repo magrathean-uk/tesatlas-hub (read only). Designs: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md and /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/design.md.
- ISS-A1332 (#13, #32): main..task/ISS-A1332-a1332. Charge counter reset held one reading; drive elevation coverage and the proposed hub-http-v1 1.4.0 profile (old clients must see exactly the 1.3 fields). Note: its coverage table has no numbered migration step; say whether that is a defect.
- M03-T26: main..task/M03-T26-repair. Broken-drive repair evidence and planner, schema v81 repair tables; planning only, no served rows change.
- FIX-B6 (#52, #53, #76): main..task/FIX-B6-b6. Single-read pack admission, batched seam publication reads, admitted watermark on promote.
- FIX-HANDOVER-TLS: main..task/FIX-HANDOVER-TLS-tls. Serving check and launch-agent probe pin the exact configured certificate (older CA-style LAN certificates accepted); no other certificate may be accepted; hand-over off the main thread.
For each: is the issue fixed, and is there a new correctness defect (data loss, wrong rows served, a weakened certificate check, an unbounded wait, a migration hazard on an existing store)? Report only P1/P2 with file, line and a concrete failure. No style, no new scope.
Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R5/findings.md: per change, verdict, then findings.
