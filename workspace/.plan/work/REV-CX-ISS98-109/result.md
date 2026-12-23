## RESULT REV-CX-ISS98-109
status: done
summary: Reviewed frozen Hub diff `4173bbbd..1a37f16c`. Journey 6 has the intended serial behaviour: old receipt 404, issued pack 200 during its lease, and pack 404 after a generation change.
changes: `.plan/work/REV-CX-ISS98-109/findings.md`, `.plan/work/REV-CX-ISS98-109/progress.md`
verification: `git show`, `git grep` and `git diff 4173bbbd..1a37f16c` inspected. `git diff --check 4173bbbd..1a37f16c` passed. No build or test execution.
risks: Offer access can bypass the lease fence, a concurrent swap can interrupt valid downloads, and pre-migration v83 diagnostics fail.
questions_for_g: none

### Findings

**Verdict: changes required.**

1. **P2** `src/api/server.rs:2224` - A granted device can fetch a known current digest it was never offered. The current delta lookup can also serve across a generation bump while the old catalogue rows remain.
2. **P2** `src/api/server.rs:2755` - A leased stream can keep delivering chunks after the vehicle grant is removed because delivery rechecks only the bearer.
3. **P2** `src/api/server/hub_sync_v1.rs:244` - If B publishes between selecting A and writing the lease, bootstrap can sign and return A as current. Prepared receipt issuance has the same gap.
4. **P2** `src/api/server.rs:2278` - A swap between the two current physical lookups can return 503 before the handler consults a valid lease.
5. **P2** `src/storage/db/catalogue_maintenance.rs:37` - Read-only `doctor` queries the missing offer table on a healthy v83 store before its first upgraded writable start.
6. **P2** `src/storage/db/pack_offers.rs:245` - Row limits allow theoretical reservations of 128 GiB per device and 1 TiB per store. There is no separate byte budget.
7. **P3** `src/storage/data_recovery/encrypted_backup.rs:499` - A fresh encrypted backup pins and copies expired lease-only files that reclaim has yet to unlink.
8. **P3** `src/storage/db/pack_offers.rs:275` - A clock rollback during deletion grace can make an expired digest fetchable again.
9. **P3** `src/api/server.rs:949` - HEAD runs the offer reservation while Axum strips the signed control body.
10. **P3** `src/api/server/hub_sync_v1.rs:965` - A stored changed-set receipt with a damaged signature can still create leases.
11. **P3** `src/api/server.rs:2316` - A resume carrying another pack’s `If-Range` ETag still receives 206. The returned bytes match the requested digest.
