# Brief REV-CX-STORAGE-T3a - Tier A review of the frozen physical base record and its retention

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STORAGE-T3a-t3a frozen at 98ba14c2, base 4173bbbd (one commit). Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/STORAGE-T3a.md (scope and acceptance) and /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md section 3. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md.
Read with git show, git diff 4173bbbd..98ba14c2, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style, one pass. Report each defect once with file, line and a concrete failure, ordered P1 to P3. What matters most:
1. Retention: after a freeze, can pack garbage collection, repair, reconcile, `storage-census --reclaim`, expiry of old heads, backup member selection or restore delete or omit a pack the frozen record names, in any order of later head publications, crashes or restarts?
2. Freeze: can it record a head that is not the verified, served, current head (a race with a publication or import under the gate, a withheld or restating head, a pending import-publication intent)? Is the insert atomic with those checks?
3. Fail-closed reach: a damaged record now makes every reader of the shared reference set refuse (terrain cleanup, unpublished-pack cleanup, backups). Is there any path where that refusal blocks serving, collection or a hand-back on a store that never froze anything, or turns into a permanent lockout with no operator remedy?
4. Stores with no frozen record: behaviour unchanged, including census counts and backup contents?
5. Provenance (rule `hub-id-range/v1`): is it sufficient and correct for a later task to tell imported rows from Hub rows in the frozen packs for every one of the eleven tables, or is there a table or id class it misclassifies?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3a/findings.md with verdict approve or changes required.
