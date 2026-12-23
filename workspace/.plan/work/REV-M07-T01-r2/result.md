## RESULT REV-M07-T01-r2
status: done
summary: verdict: changes-required - E1: the options misstate App M02 start conditions. The corrected protocol facts match the source.
reviewed: 734fc0aba6a655061a8e91baf9d970e084c92b10
changes: none
verification: git rev-parse HEAD, git status --short and targeted source/schema inspection - pass; clean-development doctor - fail. No builds, servers or test suites.
risks: Runtime walkthrough and App validation remain unverified; doctor reports GUI environment, Xcode routing and lifecycle-lock failures, with project ownership registration unverified.
questions_for_g: none
### Findings

Hub paths are relative to the frozen checkout. `ws:` means `/Users/owner/dev/source/teslatlas-service/`.

- Delta correction - matches: complete affected-root context is included, and unchanged rows receive the context role. Evidence: src/import/source_db/physical_delta_compare.rs:83; src/import/source_db/physical_delta_pack.rs:542.
- Expiry correction - matches: delta availability uses the retained base's expiry; an expired retained base resolves to 422 unknown_base_receipt. Evidence: src/storage/db/physical_v3_admission.rs:915; src/storage/db/physical_v3_admission.rs:1199; src/api/server/hub_sync_v1.rs:808; src/api/server/hub_sync_v1.rs:1019.
- Walkthrough correction - matches as an inference: discovery schemas differ only in their identifier and accept any 1.x.y profile. A 1.3.0 identity does not cause rejection. Evidence: protocol/docs/reference/current-hub.md:387; protocol/profiles/hub-http-v1/1.2.0/discovery.schema.json:84; protocol/profiles/hub-http-v1/1.3.0/discovery.schema.json:84.
- Live-data remedy correction - matches: the importer publishes physical stages while collection publishes lineage deltas. Importing a pure source stage does not establish delivery of Hub-only rows. Evidence: src/import/source_db/importer.rs:848; src/collection/collector/owner_supervision.rs:1792; docs/development/v7/live-sync-wire.md:42.
- Expired-base recovery omission - addressed accurately: the 1.5 design retains head identities for signed rebases; unknown identities still receive 422. Evidence: docs/development/v7/live-sync-wire.md:31; protocol/profiles/hub-sync-v1/1.5.0/profile.json:103.
- Catch-up omission - addressed accurately: periodic folds force replacements; avoiding folds leaves growing journals and replay from step one. Evidence: docs/development/v7/live-sync-wire.md:61.
- Upgrade omission - addressed accurately: manifest-only adoption avoids pack downloads when the compared head identity matches; otherwise bootstrap is required. Evidence: protocol/profiles/hub-sync-v1/1.5.0/profile.json:50.
- Signing-key uncertainty - correctly retained: the Hub emits 1.3.0, the 1.4 schema requires 1.4.0, and the 1.5 candidate explicitly uses the 1.3 document. App strictness remains unknown. Evidence: src/api/server.rs:2020; protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json:21; protocol/profiles/hub-sync-v1/1.5.0/profile.json:258.

- Option A - its wire, freshness and conditional upgrade consequences are supported. Deferring 1.5 while gating handover is accurately presented as a proposed plan decision. Evidence: src/api/server/hub_sync_v1.rs:217; docs/development/v7/live-sync-wire.md:7; protocol/profiles/hub-sync-v1/1.5.0/profile.json:50.
- Option B - accurately places unimplemented live-wire work and the unresolved catch-up decision before H1; non-head replacement costs remain. Evidence: src/api/server/hub_sync_v1.rs:222; docs/development/v7/live-sync-wire.md:20; docs/development/v7/live-sync-wire.md:26; docs/development/v7/live-sync-wire.md:61.
- E1 - ws:.plan/work/M07-T01/decision.md:69 says Option A “Starts M02 now” and Option B makes M02 wait. Both need qualification: App M02 starts when M07-T06 is approved, after M07-T02; M02-T02 alone may precede H1 under either option. Correct this to “unblocks H1 without waiting for 1.5, then M02 follows approval”, preserving the early-task exception. Evidence: ws:app/.plan/DECISIONS.md:25; ws:app/.plan/milestones/M02-hub-data-core.md:8; ws:.plan/milestones/M07-clients.md:71.
