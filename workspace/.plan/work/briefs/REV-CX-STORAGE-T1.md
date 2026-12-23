# Brief REV-CX-STORAGE-T1 - Tier A review of the compact kept archive

## Context
- Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STORAGE-T1-st1 frozen at 5924a944, base main 7354fb78. Two commits: 495149d4 (kept archive, record swap, hand-back/month-retry/legacy conversion) and 5924a944 (backup/restore of the archive).
- Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md sections 1, 2 and implementation item 1. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T1/notes.md.
- Read with git show, git diff 7354fb78..5924a944, git grep. Do not check out, switch branches or build (no cargo).

## Task
Correctness and fence only, no style. Above all: can the archive path ever lose or alter logical rows or the source binding (hand-back heads/deltas differing from the raw-stage path)? Can a crash at any point leave a half pair, a dangling catalogue reference, or delete the only valid base (raw or archive)? Is decoded content authenticated before the planner edits it, and are the decoded-size cap and free-space admission enforced on every decode? Can legacy raw bases be removed before a verified conversion commits? Do backup and restore carry, verify and refuse correctly, and can restore accept a mismatched or extra kept file? Does the no-op or served-head path decompress? Report each defect once with file, line and a concrete failure. One pass only.

## Output
/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T1/findings.md: verdict approve or changes required, then the findings (P1/P2/P3).
