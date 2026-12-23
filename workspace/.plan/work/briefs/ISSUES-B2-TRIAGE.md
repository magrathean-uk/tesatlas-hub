# ISSUES-B2-TRIAGE - sort the open review issues (read only)

Public repo magrathean-uk/tesatlas-hub (use `gh issue list/view`, read only; never comment, label or close). Hub checkout /Users/owner/dev/source/teslatlas-service/hub at origin/main 2012bb8b (git show/grep only; no build).
About 45 open issues are review findings named `Pnn-Fnn: ...` (issue #9 is the tracker; leave it). Many may already be fixed on main by merged pull requests or by M08 tasks.

For each open finding issue decide one of: FIXED (cite the main commit that fixes it), FIX (still true on main; one line saying where and the smallest change), DECLINE (not reachable or intended; one line why), or DUP (of which).
Group the FIX ones into batches of independent changes by file area (at most 6 batches), each batch small enough for one writer.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md (a table: issue, id, verdict, reason/commit, batch) and the batch list. Correctness only.
