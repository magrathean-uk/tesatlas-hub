## RESULT REV-CX-STORAGE-T3a
status: done
summary: Changes required. Reviewed Hub `98ba14c2` against `4173bbbd`. A damaged record key can leave frozen history eligible for deletion after the old head expires.
changes: `.plan/work/REV-CX-STORAGE-T3a/findings.md`, `.plan/work/REV-CX-STORAGE-T3a/progress.md`
verification: `git show`, `git diff 4173bbbd..98ba14c2` and `git grep` completed. `git diff --check 4173bbbd..98ba14c2` passed. Static review only.
risks: none
questions_for_g: none

### Findings

1. **P1** `src/storage/db/frozen_physical_base.rs:265` A damaged key prefix hides the record from reference selection. After a successor head publishes and the old retention expires, reclaim can delete the frozen packs and a directory backup can omit them.
2. **P2** `src/storage/db/frozen_physical_base.rs:369` A collection window can close during pack verification, making the head unservable while leaving its receipt unchanged. Freeze can still insert it. A retry also returns the existing record before checking whether the head is served.
3. **P2** `src/storage/db/frozen_physical_base.rs:152` The ID rule misclassifies imported settings, addresses and geofences whose IDs fall in the Hub range. A later publisher could drop an imported address still referenced by a drive.
4. **P2** `src/storage/db/frozen_physical_base.rs:245` Changing one lower-case hex digit of the logical digest can pass backup and restore checks. The restored record then fails frozen-base verification even though its packs are intact.
5. **P2** `src/storage/db/frozen_physical_base.rs:281` One detected malformed record blocks repair, diagnostics and both backup paths across the store. There is no supported in-place recovery when no healthy backup contains that record.
6. **P3** `src/storage/db/catalogue_maintenance.rs:174` Never-frozen stores now emit a zero-valued `frozen_bases` field in census and reclaim JSON. Existing counts and backup member selection are unchanged.
