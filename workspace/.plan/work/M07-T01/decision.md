# M07-T01 - served profile set and DEC-003 test (revision 2, after REV-M07-T01)

Evidence is from the `hub/` checkout at hub@734fc0a, read only. Paths are relative to `hub/`; workspace-root paths carry the prefix `ws:` (for example `ws:.plan/DECISIONS.md`, `ws:docs/development/MASTER_PLAN.md`, `ws:teslatlas-home-assistant/...`). Revision 1 wrongly placed `docs/development/v7/*.md` in the workspace; they live in `hub/`.

## 0. Review disposition (REV-M07-T01, verdict changes-required)

| Reviewer point | Disposition | Evidence |
|---|---|---|
| Claim 1, five verdicts | confirmed, unchanged | section 1 |
| Claim 2: one head behind gets "changed rows only" | refuted, corrected: the delta also carries unchanged context rows (complete target roots, every position or charge sample of an impacted drive or charge) | `src/import/source_db/physical_delta_compare.rs:76-90`; role `context` vs `changed` `src/import/source_db/physical_delta_pack.rs:542-546`; contract `closure`, `full_row_rule` `protocol/profiles/hub-sync-v1/1.4.0/physical-delta-pack-v1-contract.json:24`, `:29` |
| Claim 2: an expired delta yields the 409 replacement | refuted, corrected: the delta shares the base's expiry; an expired base resolves to nothing and the Hub answers 422 `unknown_base_receipt` | `src/storage/db/physical_v3_admission.rs:915`, `:1199`; `src/api/server/hub_sync_v1.rs:799-808`, `:1017-1023` |
| Claim 3, signing-keys `profile_id` | confirmed; context added: the 1.5.0 candidate deliberately uses the 1.3.0 key document | stale item 3 |
| Stale item 4, current-hub walkthrough "exits on 1.3.0" | refuted, corrected: the 1.2.0 discovery schema accepts any `hub-http-v1@1.x.y` and has the same required set as 1.3.0, so the walkthrough passes on a 1.3.0 Hub (inferred: not executed); only its naming is stale | stale item 4 |
| Stale item 13, line drift | confirmed | stale item 13 |
| Omission: "next import rotation" as the live-data remedy | accepted; revision 1's inference withdrawn | section 2, last paragraph |
| Omissions: 1.5.0 expired-base recovery, open catch-up trade-off, manifest-only upgrade | accepted | section 2 and section 4 |

## 1. Status table

| Profile | Verdict | Status field today | Evidence |
|---|---|---|---|
| hub-http-v1 1.2.0 | retired as the advertised revision; its keys survive as 1.3.0 deprecated aliases | `served` (`protocol/profiles/hub-http-v1/1.2.0/profile.json:898`) | Discovery names only 1.3.0: `src/api/server.rs:106`, `:1477`; tests `src/api/server/tests/discovery.rs:199`, `src/api/server/tests/b3_c6_c1.rs:292`; aliases `protocol/profiles/hub-http-v1/1.3.0/profile.json:230` (`previous_profile` 1.2.0); "retained" `protocol/docs/reference/verification.md:18`. |
| hub-http-v1 1.3.0 | served | `served` (`protocol/profiles/hub-http-v1/1.3.0/profile.json:992`) | `src/api/server.rs:106`, `:1477`; tests above; `protocol/docs/reference/verification.md:19`; SDK target `sdk-typescript/docs/compatibility.md:5`. |
| hub-sync-v1 1.3.0 | served (legacy and lineage 2.1 path) | `candidate` (`protocol/profiles/hub-sync-v1/1.3.0/profile.json:78`) | Selector constant `src/api/server.rs:101`; exact-header match `src/api/server/hub_sync_v1.rs:213-216`; dispatch `:368-410`; signing keys `src/api/server.rs:2020`; tests `src/api/server/tests/hub_sync.rs:125`, `:2035`, `:2120`; selector unit test `hub_sync_v1.rs:1061-1097`. On a schema 2.2 base a 1.3 client only gets a 409 rebase (`tests/hub_sync.rs:210-213`). |
| hub-sync-v1 1.4.0 | served | `candidate` (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:33`) | Constant `src/api/server/hub_sync_v1.rs:12`; selector `:217-220`; dispatch `:354-366` to `serve_physical_changes_since_14` `:755-921`; tests `tests/hub_sync.rs:63`, `tests/lineage_manifest.rs:243`; "Served through its selector (candidate contract)" `protocol/docs/reference/verification.md:21`. |
| hub-sync-v1 1.5.0 | candidate, not served | `candidate` (`protocol/profiles/hub-sync-v1/1.5.0/profile.json:263`) | Any header other than exact 1.3 or 1.4 is `Unsupported`, 406 (`src/api/server/hub_sync_v1.rs:209-223`); no `live_sequence` in `src/` (rg); `protocol/docs/reference/verification.md:22`; "Not implemented" `docs/development/v7/live-sync-wire.md:3`. |

Serving and status fields disagree (sync 1.3.0 and 1.4.0 `candidate` but served; http 1.2.0 `served` but not advertised). `protocol/docs/reference/verification.md:12` treats serving and runtime admission as separate notions; M07-T02 aligns the fields.

## 2. DEC-003 condition: does a 1.4.0 client that pulls again after its cursor receive unchanged history again?

Answer: **yes.** The literal DEC-003 trigger is met. Unchanged rows are resent on every path except the no-op: as bounded context on the normal one-step delta, and as the whole history on every lagging or expired path. It is not the entire history on every pull.

| Client base | Hub answer | Unchanged data resent | Evidence |
|---|---|---|---|
| Current head | signed `no_op` (200) | none | `src/api/server/hub_sync_v1.rs:832-850`; `tests/hub_sync.rs:204` |
| Immediate predecessor, retained, stored delta present | `physical_changed_set` | bounded: changed rows plus full context of every impacted drive or charge root (all its positions or samples) | `hub_sync_v1.rs:851-872`; context as in section 0; `tests/hub_sync.rs:171` |
| Immediate predecessor, retained, delta never built (preparation failed) | signed 409 with every chunk of the head | all history | Fallback `src/sync/physical_publication.rs:261-266`; `hub_sync_v1.rs:877`, `:884-921` |
| Two or more heads behind, retained | same complete 409 replacement | all history | Only `base + 1` looks for a delta: `hub_sync_v1.rs:851`; `tests/hub_sync.rs:215-253` |
| Any base whose retention expired | 422 `unknown_base_receipt` (unsigned, not retryable) | all history once the client re-bootstraps (inferred: the 1.4 profile does not name the recovery; the 1.5 design states drop-and-bootstrap at `docs/development/v7/live-sync-wire.md:50`) | `src/storage/db/physical_v3_admission.rs:915`, `:1199`; `hub_sync_v1.rs:808`, `:1017-1023` |

A replacement cannot reuse held chunks: packs embed head `snapshot_id` and `head_sequence` (`src/sync/hub_pack/sqlite_v2_2.rs:44`, `:133`; checked `src/sync/hub_pack/model.rs:1180-1184`) and are content-addressed (`hub_sync_v1.rs:976-982`); stated in `docs/development/v7/live-sync-wire.md:11`.

1.5.0 does not cut that cost by itself: it drops the 1.4 single-step delta and answers any non-head base with a complete replacement (`docs/development/v7/live-sync-wire.md:20`). What it adds is a live axis so heads rotate rarely, and a lifetime head ledger for signed rebases after pack expiry (`:31-32`). Its catch-up and journal cost is open: periodic folds force every client, current ones included, into a full replacement; no folds means growing journals and replay from step 1 (`:61`).

The larger gap is not retransfer but freshness. A 1.4 client holds a PhysicalV3 checkpoint; only the importer rotates physical heads and the live collector publishes lineage 2.1 (`docs/development/v7/live-sync-wire.md:7`; `ws:docs/development/MASTER_PLAN.md:388`). Revision 1 inferred that live drives reach a 1.4 App at the next import rotation; that is withdrawn. A rotation from a pure source stage leaves live-only rows out of the new head, which is why 1.5.0 needs the importer to union the live-row store first (`docs/development/v7/live-sync-wire.md:42`), and after handover the source application has stopped (`:43`). So under 1.4 alone, a drive collected live after handover never reaches the App through sync (inferred). Before handover TeslaMate stays the refresh owner (`ws:AGENTS.md`, scope rules), imports keep rotating heads and 1.4 delivers new drives at each rotation, at full-replacement cost for clients more than one head behind.

## 3. Stale or contradictory profile claims (input for M07-T02 and M07-T03; none fixed)

1. `protocol/profiles/hub-sync-v1/1.3.0/profile.json:78` and `1.4.0/profile.json:33` say `candidate`; the runtime serves both.
2. `protocol/profiles/hub-http-v1/1.2.0/profile.json:898` says `served`; no Hub names it (`src/api/server.rs:106`).
3. `src/api/server.rs:2017-2020` emits signing-keys `profile_id` `hub-sync-v1@1.3.0` on every route; `protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json:20-21` requires `hub-sync-v1@1.4.0` and the 1.4.0 profile names that schema (`1.4.0/profile.json:31`), so a strict 1.4 client rejects the document. The 1.5.0 candidate instead says the 1.3.0 document is the wire document (`1.5.0/profile.json:258-259`) while still naming the 1.4.0 schema (`:261`). Fix the 1.4.0 profile rule or the Hub; whether the App validates strictly is unknown.
4. `protocol/docs/reference/current-hub.md:6-9` says a current Hub names `hub-http-v1@1.2.0`, and the walkthrough (`:336-337`, `:599`, `:718`) is framed around 1.2.0. It still validates a 1.3.0 Hub: the schema it loads (`:387`) has profile pattern `1.x.y` (`protocol/profiles/hub-http-v1/1.2.0/discovery.schema.json:82-85`) and the same required members as 1.3.0 (inferred pass, not run). Stale naming, not a broken check.
5. `protocol/README.md:29-32`: a historical "current source names 1.2.0" sentence sits in the current-state list.
6. `docs/development/v7/hub-http-v1-profile.md:1`, `:7`, `:15`, `:24`, `:81` still describe 1.2.0 as the served profile, with no superseded marker.
7. `protocol/docs/reference/verification.md:20-21` "Served (candidate contract)" contradicts the status fields of item 1.
8. `protocol/docs/reference/product-versioning.md:19` and `protocol/docs/reference/hub-sync.md:198` call sync 1.3.0 "the candidate" contract although it is served.
9. `sdk-typescript/src/hub/client.ts:1084`, `:1090` cite `hub-http-v1@1.2.0` rules in a 1.3.0 client (`sdk-typescript/README.md:43`); minor, check the rules are unchanged.
10. `ws:teslatlas-home-assistant/compatibility/hub.json:3-5` accepts `hub-http-v1@1.0.0`, retired (`protocol/README.md:31-32`); the client pins it (`ws:teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:48`, sent `:350`), as do its `README.md:20`, `docs/reference/product-versioning.md:13`, `docs/reference/protocol-readiness.md:3`. Runtime behaviour against a 1.3.0 Hub is unknown; M07-T03 tests it.
11. `ws:.plan/ARCHITECTURE.md:40` says "discovery advertises 1.3.0 (`:101`)"; `server.rs:101` is the sync selector and signing-keys constant, discovery is `server.rs:1477`.
12. `ws:.plan/DECISIONS.md` DEC-003 (approver auto, freezes 1.4.0) conflicts with `ws:docs/development/MASTER_PLAN.md:388`, which names 1.5.0 the App v7 path with live-after-handover acceptance; the master plan wins on scope. Needs G (DEC-005).
13. `docs/development/v7/live-sync-wire.md:12`, `:20` cite `hub_sync_v1.rs:838` for the `base + 1` rule; it is now `:851`.

## 4. Options for G (mine and the reviewer's)

| | Option A (mine): freeze H1 on 1.4.0 now, 1.5.0 as a declared follow-on | Option B (reviewer): keep live-after-handover in H1; settle the 1.5.0 catch-up design before freezing |
|---|---|---|
| What is frozen | http 1.3.0 + sync 1.4.0, with the gap written into the H1 contract | http 1.3.0 + sync 1.5.0, once the `live-sync-wire.md:61` question is decided and the Hub serves it |
| App v7 | Starts M02 now on a served, tested wire. Shows new drives only at import rotations while TeslaMate refreshes; after handover, live drives do not appear (inferred). Moving to 1.5.0 later is manifest-only on the same head, no pack re-download (`1.5.0/profile.json:50`) | M02 waits for a Hub that does not exist yet (no selector, no live store, no converter: `docs/development/v7/live-sync-wire.md:24-33`). One sync path to build in the App, no second migration |
| Hub plan | 1.5.0 stays planned work; the TeslaMate-to-Hub handover (G2-4) is gated on 1.5.0 shipping, or post-handover drives are lost to the App | 1.5.0 Hub work (store, converter, journal, ledger, importer union) moves onto H1's critical path ahead of M07-T06 |
| Retransfer | 1.4 costs as in section 2 until 1.5.0 | Same full replacement for any non-head base (`:20`); the fold policy decides how often |
| Risk | Two App sync revisions; the gap is easy to forget unless the handover gate is recorded | Schedule: unresolved design plus a not-implemented wire blocks App v7 |

Recommendation: Option A, with the handover gate made explicit. The DEC-003 trigger is met literally, but 1.5.0 neither cuts retransfer nor exists, and the freshness gap only bites after a handover that is not authorised yet. The reviewer's option is the right one if G wants App v7 to ship only once live-after-handover works.

## 5. Proposed DECISIONS.md entry

## DEC-005 Served profile set and App v7 H1 sync revision
- date: 8 November 2026
- decision: Served: `hub-http-v1@1.3.0`, `hub-sync-v1@1.3.0` (legacy and lineage 2.1 path) and `hub-sync-v1@1.4.0`. Retired as advertised revision: `hub-http-v1@1.2.0` (keys kept as 1.3.0 aliases). Candidate, not served: `hub-sync-v1@1.5.0`. M07-T01 found the DEC-003 condition met: 1.4.0 resends unchanged rows as bounded context on one-step deltas and the whole history on lagging, undelivered-delta and expired-base paths. App v7 H1 freezes `hub-http-v1@1.3.0` with `hub-sync-v1@1.4.0` and states in the contract that live-collected drives after handover are not delivered under H1; 1.5.0 follows as a separate revision, and the TeslaMate-to-Hub handover waits for it (Option A, proposed; Option B in M07-T01 section 4).
- options: (A) H1 on 1.4.0, 1.5.0 follow-on, handover gated on 1.5.0 (proposed); (B) H1 on 1.5.0 after its catch-up design is settled and the Hub serves it; (C) H1 on 1.4.0 and drop 1.5.0, which breaks the MASTER_PLAN 2026-10-08 acceptance.
- why: 1.4.0 is the only PhysicalV3 revision the Hub serves and tests. 1.5.0 does not reduce retransfer, is not implemented, and has an open fold and journal trade-off. The freshness gap affects only post-handover data, and handover is not authorised.
- consequences: M07-T02 sets status fields to the section 1 verdicts and fixes items 1 to 9 and 11 to 13; M07-T03 re-baselines Home Assistant (item 10). The signing-keys mismatch (item 3) is a Hub or profile defect to fix before M07-T06 freezes H1. A handover gate on 1.5.0 enters the Hub plan. Adopting 1.5.0 needs its own decision and a re-baseline of both plans; the App upgrade is manifest-only on the same head.
- approver: G (reconciles DEC-003 with a master-plan product ruling).
