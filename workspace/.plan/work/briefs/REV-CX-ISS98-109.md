# Brief REV-CX-ISS98-109 - Tier A review of issues #98 and #109 (offered packs fetchable across a swap)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/ISS98-109 frozen at 1a37f16c, base main 4173bbbd (commits 44be5711 "Fixes #98", 1a37f16c "Fixes #109"). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/ISS98-109.md. Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md, rows #98 and #109 and section "#98 and #109 - finite offers, not indefinite retention". Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/ISS98-109/notes.md.
Read with git show, git diff 4173bbbd..1a37f16c, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Access: can any device fetch an object it was never offered, after revocation, after its vehicle grant is removed, after a restore generation, or with a digest or range that does not match the offered object? Does every fetch recheck pairing, grant, generation and digest? Is anything old advertised as current?
2. Retention: are leased objects kept by reclaim, repair, garbage collection and backup exactly while the lease lives, and freed after; can expiry delete an object a current head still needs? Is the new schema rung (migrations.rs) safe on upgrade of an installed store at v83?
3. Bounds: the author notes no byte cap on leases (row caps only) and a 24 h grace. Is there a way for one device to grow retained bytes without limit?
4. The changed expectation in src/sync/prepared_map/journey6_invalidation.rs: is the new behaviour (old receipt 404, issued pack 200 while leased, 404 after a restore generation) what the issues ask for, with no other contract weakened?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/findings.md with verdict approve or changes required.
