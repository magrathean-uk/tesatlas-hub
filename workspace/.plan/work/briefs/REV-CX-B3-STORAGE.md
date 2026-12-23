# Brief REV-CX-B3-STORAGE - Tier A review of three storage changes

## Context
- Hub repository /Users/owner/dev/source/teslatlas-service/hub. Three branches, each one change on main 2012bb8b, frozen:
  - task/M08-T29-t29 at f5ebb657 (storage-census and --reclaim: deletes files it judges unneeded). Acceptance "### M08-T29" in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T29/notes.md.
  - task/M08-T31-t31 at 0ff73aef (updates-only no-op answered from the stored signed pack; legacy packs digest-checked before serving). Acceptance "### M08-T31", same file; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T31/notes.md.
  - task/M06-T21-t21 at 8f36afd4 (encrypted backup space budget and scratch placement). Acceptance "### M06-T21" in the M06 milestone file under /Users/owner/dev/source/teslatlas-service/.plan/milestones/; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T21/notes.md.
- Read with git show, git diff 2012bb8b..<commit>, git grep. Do not check out, switch branches or build (no cargo).

## Task
Correctness and fence only, no style. Above all: can --reclaim delete anything still referenced, in use, pinned by a backup, inside a retention or download grace, or outside the store; can it run without the lock and gate? Can a damaged or mismatched pack be served, or a stale no-op answer be given for changed content? Can a backup write scratch inside the data folder or destination, exceed the budget, or leave the store in a worse state when refused? Report each defect once with file, line and a concrete failure. One pass only.

## Output
/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-B3-STORAGE/findings.md: per change, verdict approve or changes required, then the findings.
