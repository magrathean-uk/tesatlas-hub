## RESULT REV-M07-T01
status: done
summary: verdict: changes-required - claim 2 is refuted as written; stale-list claim 4's rejection inference is also refuted.
reviewed: 734fc0aba6a655061a8e91baf9d970e084c92b10
changes: none
verification: git rev-parse HEAD and targeted rg/nl/sed source inspection - pass; clean-development doctor - fail; no builds, servers or test suites run.
risks: Runtime and App acceptance remain unverified. Clean-development reported GUI environment, Xcode routing and lifecycle-lock failures; project ownership registration is unverified.
questions_for_g: Does H1 explicitly exclude live history after handover? Recommend retaining that acceptance and resolving the 1.5.0 catch-up design before freezing it.
### Findings
All paths below are relative to the frozen Hub snapshot.
Claim 1 - profile verdicts:

| Profile | Assessment | Evidence |
|---|---|---|
| hub-http-v1 1.2.0 | confirmed: retired as the advertised revision; retained contract and compatible aliases survive | src/api/server.rs:106; protocol/docs/reference/verification.md:18 |
| hub-http-v1 1.3.0 | confirmed: served and advertised | src/api/server.rs:106; src/api/server.rs:1477 |
| hub-sync-v1 1.3.0 | confirmed: served | src/api/server/hub_sync_v1.rs:213; src/api/server.rs:1827 |
| hub-sync-v1 1.4.0 | confirmed: served | src/api/server/hub_sync_v1.rs:217; src/api/server.rs:1830; src/api/server/hub_sync_v1.rs:364 |
| hub-sync-v1 1.5.0 | confirmed: candidate, not served | protocol/profiles/hub-sync-v1/1.5.0/profile.json:263; src/api/server/hub_sync_v1.rs:209; src/api/server.rs:1833 |

Claim 2 - refuted as written:
- confirmed: a valid current-head checkpoint receives a signed no-op - src/api/server/hub_sync_v1.rs:832.
- refuted: one head behind receives only changed rows. The delta includes unchanged context, including complete position/sample sets for affected roots - src/import/source_db/physical_delta_compare.rs:83; src/import/source_db/physical_delta_pack.rs:542; protocol/profiles/hub-sync-v1/1.4.0/physical-delta-pack-v1-contract.json:24.
- confirmed: a recognised, retained base two or more heads behind receives a signed 409 referencing every current-head chunk. An immediate predecessor without a stored delta also takes this path - src/api/server/hub_sync_v1.rs:851; src/api/server/hub_sync_v1.rs:877; src/api/server/hub_sync_v1.rs:884. Preparation failure permits this fallback - src/sync/physical_publication.rs:261.
- refuted: expiry unconditionally produces that replacement. Delta availability shares the retained base's expiry; once the base expires, resolution returns 422 unknown_base_receipt - src/storage/db/physical_v3_admission.rs:915; src/storage/db/physical_v3_admission.rs:1199; src/api/server/hub_sync_v1.rs:808; src/api/server/hub_sync_v1.rs:1019.
- confirmed: replacement packs carry head-specific identity, preventing reuse of prior-head pack bytes - src/sync/hub_pack/sqlite_v2_2.rs:44; src/sync/hub_pack/sqlite_v2_2.rs:133.

Claim 3 - confirmed: every successful signing-key document names 1.3.0 through the fixed constant. The 1.4.0 schema requires 1.4.0, so strict validation rejects it - src/api/server.rs:101; src/api/server.rs:1964; src/api/server.rs:2020; protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json:21.

Three further stale-list claims:
- Item 1 - confirmed: sync 1.3.0 and 1.4.0 retain candidate fields despite their implemented routes - protocol/profiles/hub-sync-v1/1.3.0/profile.json:78; protocol/profiles/hub-sync-v1/1.4.0/profile.json:33; selector evidence above. Serving and runtime admission are separate - protocol/docs/reference/verification.md:12.
- Item 4 - refuted in part: the guide's current-source naming is stale, but its discovery walkthrough does not reject 1.3.0 merely because of the profile identity. It validates using a schema accepting any 1.x minor - protocol/docs/reference/current-hub.md:6; protocol/docs/reference/current-hub.md:387; protocol/profiles/hub-http-v1/1.2.0/discovery.schema.json:82.
- Item 13 - confirmed: the design cites line 838 for the single-step check, which is now at line 851 - docs/development/v7/live-sync-wire.md:12; src/api/server/hub_sync_v1.rs:851.

Material omissions affecting G's choice:
- Unchanged context is retransmitted even on the normal one-step path. The literal DEC-003 trigger is broader than decision.md's lagging-client interpretation; this does not establish that the entire history is resent on every delta.
- Expired-base recovery differs materially: 1.4.0 returns 422, whereas 1.5.0 specifies a lifetime head-identity ledger supporting signed rebases after pack expiry - docs/development/v7/live-sync-wire.md:31.
- A later ordinary import is not an established remedy for Hub-only live rows. The proposed 1.5.0 importer explicitly needs to union those rows into its source stage - docs/development/v7/live-sync-wire.md:7; docs/development/v7/live-sync-wire.md:42.
- 1.5.0 has an unresolved catch-up/storage trade-off: periodic folds force full replacements even for current clients; avoiding folds requires growing journals and replay from step one - docs/development/v7/live-sync-wire.md:61.
- Deferring 1.5.0 need not force a pack re-download when upgrading on the same head: the candidate defines manifest-only checkpoint adoption - protocol/profiles/hub-sync-v1/1.5.0/profile.json:50. It also explicitly uses the existing 1.3.0 signing-key document - protocol/profiles/hub-sync-v1/1.5.0/profile.json:258.
