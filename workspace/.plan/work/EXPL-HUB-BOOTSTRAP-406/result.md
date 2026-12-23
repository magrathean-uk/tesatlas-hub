## RESULT EXPL-HUB-BOOTSTRAP-406
status: done
summary: Yes, a real owner can reach the 406. A 1.4.0 client gets an empty 406 whenever the Hub has no public PhysicalV3 (schema 2.2) head for the vehicle. Collection never creates one, and only a completed source import does.
summary: The interop fixture's default scenario models a legacy 2.1-only head, which a 1.4.0 client cannot use. That is a fixture gap for 1.4.0, not a state a completed import produces.
changes: none
verification: rg and file reads only, nothing run; pass
risks: I did not trace which production caller of the importer sets capture_physical (importer.rs:533). Whether a selected import always publishes the 2.2 head rests on that flag. The docs checked (docs/guides/*.md, docs/development/v7/*.md, DEVELOPMENT.md) did not state that an import must come before the first sync; I did not read install-docker.md or install-debian.md.
questions_for_g: none
### Findings
Can a real owner following the documented setup reach the 406? YES: a Hub paired before any import, a Hub that has only collected, and a vehicle granted with no data. The Hub's 406 has no body and the protocol sets no client action for it.
1. Handler: `manifest` (src/api/server.rs:1831) picks the profile with `bootstrap_selection` (src/api/server/hub_sync_v1.rs:209), and 1.4.0 calls `bootstrap_manifest` with physical_only=true (server.rs:1852). Every no-snapshot answer is `unavailable_bootstrap_manifest`: empty 406 with no-store (hub_sync_v1.rs:1026). Conditions:
- (a) Profile header present but not exactly one 1.3.0 or 1.4.0 value with exactly "2.1,2.2" (hub_sync_v1.rs:221; server.rs:1855).
- (b) Manifest signing key missing (hub_sync_v1.rs:239).
- (c) No pending PhysicalV3 admission row for the vehicle (hub_sync_v1.rs:263,269; physical_only skips the 2.1 lineage fallback).
- (d) A row exists but is not serve_state public_first (physical_v3_admission.rs:749; hub_sync_v1.rs:262) or fails the bounds check (physical_v3_admission.rs:1318).
A store error gives an empty 503 (hub_sync_v1.rs:266). The 1.3.0 selector instead falls back to a signed 2.1 lineage base and gives 406 only when there is none (hub_sync_v1.rs:272-298). Device-auth and vehicle-access failures answer before this, not as 406 (server.rs:1832-1846).
2. States, with what a 1.4.0 client gets:
- Paired before any import or collection: 406 if the vehicle is granted. If the vehicle is not granted, the vehicle-access denial answers instead (server.rs:1842; not read, inferred 404).
- After a completed import from the supported source: 200 with a signed 2.2 manifest (hub_sync_v1.rs:247-260). A selected import publishes the physical head after its legacy commit (importer.rs:779-795; physical_publication.rs:239,277). If that publish fails, the legacy head stays (inferred) and the client gets 406.
- Collected only: 406. The only non-test caller of the physical publisher is the importer (importer.rs:786), and the live overlay is 1.5, which no Hub serves (protocol/docs/reference/hub-sync.md:41; docs/development/v7/live-sync-wire.md:19).
- Restored from backup: the restore copies hub.sqlite and packs (src/storage/data_recovery.rs:1162-1194). Inferred: the answer is whatever the backed-up state gave, and a restore creates no head.
- Vehicle granted with no data: 406 (hub_sync_v1.rs:269-271). Only a client sending no profile header gets the legacy empty 404 no_full_snapshot (server.rs:1840).
Protocol: protocol/profiles/hub-sync-v1/1.4.0/profile.json:2 (bootstrap_rule) and openapi.json:107 define the empty no-store 406 when no 2.2 head exists. hub-sync.md:208 covers the bad-selector 406. None of these says what the client does next, and no document defines the 406 per owner state.
3. Fixture: the default scenario B1 seeds 2.1 lineage snapshots and an older updates-2.2 publication (tests/interop/seed.rs:444). Only scenario physical-v3-public-513, built with the interop-fixture feature, seeds a PhysicalV3 admission (seed.rs:457-466,784; examples/interop_fixture.rs:68). That scenario skips the credential seeding (seed.rs:472), so it is not a drop-in replacement (inferred).
Not determined: the production capture_physical caller. `rg -n "capture_direct_import_snapshot\(" src/import/source_db/importer.rs` would settle it.
