## RESULT REV-CX-RECHECK-ISS98-109
status: done
summary: Verdict changes required at `2d14fd51`. Eight findings closed, three remain open, and the repair introduced one P2.
changes: `.plan/work/REV-CX-RECHECK-ISS98-109/findings.md`, `.plan/work/REV-CX-RECHECK-ISS98-109/progress.md`
verification: `git show`, `git diff` and `git grep` source inspection completed. `git diff --check 1a37f16c..2d14fd51` and report checks passed. Source inspection only.
risks: none beyond the findings below
questions_for_g: none

### Findings

1. **CLOSED** Current delta fetch checks the source generation. Current-head access remains grant-based as ruled. `src/storage/db/physical_v3_admission.rs:1686`
2. **CLOSED** Rotated streams recheck the lease, grant and generation before each chunk. `src/api/server.rs:2579`, `src/api/server.rs:2670`
3. **CLOSED** A head or import revision that moves before reservation commits no lease and produces no signed offer for the stale selection. Bootstrap reselects once. The other offer routes return 503. Leases committed before a rotation survive it, subject to the authorised limits and the fetch gap in finding 4. `src/storage/db/pack_offers.rs:239`, `src/api/server/hub_sync_v1.rs:253`, `src/api/server/hub_sync_v1.rs:1176`
4. **OPEN** If a successor becomes blocked between the pack lookup’s two reads, the route returns 503 even when the device holds a live lease. `src/storage/db/physical_v3_admission.rs:1151`, `src/api/server.rs:2296`, `src/api/server.rs:2313`
5. **CLOSED** Read-only inventory and census treat the absent v83 lease table as empty. `src/storage/db/pack_offers.rs:494`, `src/storage/db/catalogue_maintenance.rs:280`
6. **OPEN** A clock rollback can bring old lease references back after a reservation has reused their byte budget. Both sets then pin bytes above the 1 GiB device or 4 GiB store cap. `src/storage/db/pack_offers.rs:243`, `src/storage/db/pack_offers.rs:454`, `src/storage/db/pack_offers.rs:503`
7. **OPEN** An observed expiry deletes the row the encrypted backup uses to identify an expired lease-only pack. Until reclaim removes the file, the next backup can archive it. `src/storage/db/pack_offers.rs:431`, `src/storage/db/pack_offers.rs:537`, `src/storage/data_recovery/encrypted_backup.rs:531`
8. **CLOSED** The persisted deletion prevents an observed expired lease from reviving after a clock rollback or restart. `src/storage/db/pack_offers.rs:394`, `src/storage/db/pack_offers.rs:431`
9. **CLOSED** HEAD on the manifest and prepared receipt creates no lease. `src/api/server.rs:1872`, `src/api/server.rs:2060`, `src/api/server/hub_sync_v1.rs:1193`
10. **CLOSED** The changed-set signature is checked before lease reservation. `src/api/server/hub_sync_v1.rs:985`
11. **CLOSED** An If-Range mismatch yields the full 200 body. `src/api/server/pack_stream.rs:11`

**Reclaim judgement.** Deleting the last expired lease can shorten the one-hour grace for an otherwise unreferenced file. Current heads, other live leases and backup pins independently protect the file from unlinking. `src/storage/db/catalogue_maintenance.rs:16`, `src/storage/db/catalogue_maintenance.rs:324`, `src/storage/db/catalogue_maintenance.rs:584`

**New P2.** The route checks the lease before the current prepared-pack catalogue. If that lease expires mid-stream, the new chunk guard can truncate a full or ranged download while the pack remains current and the device still has its grant. `src/api/server.rs:2261`, `src/api/server.rs:2273`, `src/api/server.rs:2677`
