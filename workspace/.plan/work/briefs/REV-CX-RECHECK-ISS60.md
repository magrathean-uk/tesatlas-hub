# Brief REV-CX-RECHECK-ISS60 - one bounded re-check of the issue #60 repair

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/BATCH-A1-a1 frozen at 01acdb15. The repair is `git diff 4c6c8754..01acdb15` minus the merge de8fc4fb of the already reviewed and landed storage work (main is 5c30476e): commits 4b61a461, 72c4e4cb, 2cbceeb5, 4b2ea74b, 4ec6c56f, c8ab24be, 01acdb15. Original findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md. Author's table of finding, fix and test: the end of /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

Task: for each of the seven findings say CLOSED or OPEN with file and line. Then report only new P1 or P2 defects the repair introduced. No style, no P3, one pass. Two points to judge explicitly:
1. Finding 3's fix: any compatibility-only import now refuses the vehicle's physical head until the next import that records a capture, also on stores that had no revision before. Can a normal installed store (full imports with captures, live collection hand-backs, no compatibility-only import) ever reach that refusal, on upgrade or in daily use? Can a store be left with no way to publish a head again?
2. Finding 4's fix (`superseding`, `restore_superseded_import_publication_intent`): after abort, restart or a second retry, is exactly one committed intent live, with its files held, and no path that drops both?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-ISS60/findings.md with verdict approve or changes required.
