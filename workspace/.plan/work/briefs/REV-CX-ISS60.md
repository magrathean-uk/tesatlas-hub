# Brief REV-CX-ISS60 - Tier A review of issue #60 (coherent restart after import)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/BATCH-A1-a1 frozen at 4c6c8754, base main 8c673064 (one commit). Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md, the row for #60 and section "#60 - coherent restart after import". Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md ("#60 - what was built"). Issue #106 was not implemented in this commit and is out of scope.
Read with git show, git diff 8c673064..4c6c8754, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style. One pass. Report each defect once with file, line and a concrete failure. Questions that matter most:
1. Crash boundaries: for a kill at each durable step (capture written, intent recorded, import commit, kept adoption rename, head publication, intent cleared), does the next start finish or cleanly refuse, never serving a physical head older than the committed import and never losing the capture it needs? Is every resume step idempotent?
2. Same transaction: is the older head really marked out of date in the commit transaction for every import commit path, and does an aborted import leave no intent behind?
3. Interaction with the storage work that lands just before this: the reclaim on branch task/STORAGE-T2-st2 at 5c30476e (src/storage/db/catalogue_maintenance.rs, physical_v3_admission.rs kept references). Can `storage-census --reclaim`, pack garbage collection or backup selection delete or omit files under `packs/import-publication/` or a capture mid-adoption while an intent is pending?
4. The author's stated risk: a backup restored while a publication is unfinished leaves the 1.4 head refused until the next import. After the takeover from the source there are no further imports. Is that state reachable then, and is it permanent? Say what the smallest fix is if so.
5. Stores with no revision recorded (every installed store today): unchanged behaviour on upgrade, first hand-back and first import?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md with verdict approve or changes required, findings ordered P1 to P3.
