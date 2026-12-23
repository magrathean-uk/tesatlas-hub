---
id: M03
name: import
weight: 11
status: planned
---
# M03 import
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

TeslaMate stays untouched: the import reads TeslaMate's PostgreSQL read-only (a restored copy for the rehearsal; the beta source per G's ruling) and never writes to any source or reads its token columns.

## Goal
The full TeslaMate history imports into the Hub with per-table row parity and within the signed import ceilings; later read-only imports add only new rows; history hands over to own collection inside a window and back to import after it without lost or duplicate drives, charges or positions.

## Definition of Done
- [x] The source reader session is REPEATABLE READ READ ONLY and its test asserts it (repo hub): `rg -n "REPEATABLE READ, READ ONLY" src/import/source_db/source.rs` (evidence: .plan/work/PLAN-v2/evidence.md:12)
- [x] Review: import of B0's corpus from the restored copy completes with per-table row parity (redacted attestation `.plan/work/M03-T02/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M03-T02/`) (evidence: .plan/work/M03-T02/receipt.md, hub 194ab09, 12 November 2026: one cold and three warm imports exit 0, parity yes on every covered table of the 9 November source copy, <count> drives and <count> positions)
- [ ] Review: on the accepted build, the cold run and the median of three comparable warm runs meet the signed import ceilings (CPU, peak footprint, store size, wall time) or a dated G decision changes them (redacted attestation `.plan/work/M03-T07/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M03-T07/`)
- [ ] Import cutoff to own collection and back loses and duplicates nothing (repo hub): `cargo test --locked --lib import_seam`
- [ ] A later read-only import from a newer snapshot adds only new or changed rows (repo hub): `cargo test --locked --lib import_incremental`
- [ ] One new or corrected drive does not rebuild or retransfer unchanged history (repo hub): `cargo test --locked --lib rebuild_incremental`
- [x] Review: the G2-5 items the import and memory targets force are landed with a focused test each; the rest are in BACKLOG.md (evidence: hub cf4b2e6, 12 November 2026: M03-T03 one pack verification at admission and M03-T09 single-pass stage encoding, each with focused tests, REV-M03-T03 and REV-M03-T09 approve; the sync-module repeats are in BACKLOG.md)
- [x] Review: other-family review approves the import and storage changes (`.plan/work/REV-M03-T03/result.md`)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M03-T01 | Prepare the import sources | terra | S | size:S, gate | done |
| M03-T02 | Run the import rehearsal with parity and B0 measurements | luna | M | size:M | done |
| M03-T03 | Land the storage cost fixes the targets force | sol | L | size:L, cross-cutting | done |
| M03-T04 | Hand history between import and own collection | sol | M | size:M | superseded |
| M03-T05 | Make later imports incremental | codex | M | size:M | done |
| M03-T06 | Review the import and storage changes | sol | M | size:M | done |
| M03-T07 | Re-measure the import on the accepted build | luna | M | size:M, gate | todo |
| M03-T08 | Accept the source TeslaMate schema 20261014120000 in the importer | sol | M | size:M | done |
| M03-T09 | Cut the repeated passes in the importer that the CPU targets force | sol | L | size:L, cross-cutting | done |
| M03-T10 | Apply the import seam plan in the store | sol | L | size:L, cross-cutting | superseded |
| M03-T11 | Schema v80: hub id range, seam links, collection coverage | sol | M | size:M, risk:high, cross-cutting | done |
| M03-T12 | Hub ids allocated from the reserved range | sol | M | size:M, risk:high, cross-cutting | done |
| M03-T13 | Collection coverage kept in the store | terra | M | size:M | done |
| M03-T14 | The pure seam plan | terra | M | size:M | done |
| M03-T15 | Drives and positions applied in the store | sol | L | size:L, risk:high, cross-cutting | done |
| M03-T16 | The plan ahead of the packs, one head | sol | L | size:L, risk:high, cross-cutting | done |
| M03-T17 | Charges and charge samples through the seam | terra | M | size:M | done |
| M03-T18 | Seam repair, store side: refusal before any change, open-drive positions, inherited ownership | sol | L | size:L, risk:high, cross-cutting | done |
| M03-T19 | Seam repair, pack side: 1.4 route, position remaps, retained drives, one publication | sol | L | size:L, risk:high, cross-cutting | done |
| M03-T20 | Handback closes open sessions; promotion takes the phase from the final state | sol | M | size:M, risk:high, cross-cutting | done |
| M03-T21 | The negotiated 1.4 route carries the seam, so the App keeps syncing after a window | sol | L | size:L, risk:high, cross-cutting | done |
| INT-B10 | Integrate the seam stack (M03-T11 to M03-T21) onto Hub main | codex | M | size:M, cross-cutting | done |
| M03-T22 | A window's data reaches the App without another import | sol | L | size:L, risk:high, cross-cutting | done |
| M03-T23 | A first import onto a Hub that already collected in windows is accepted | sol | M | size:M, risk:high | done |
| M03-T24 | One-transaction window rebind, the 2.1 range in the 2.2 rebase hint, and import source files under 3000 lines | sol | M | size:M, risk:high | done |
| M03-T25 | The import works with a source that holds broken drives | codex | M | size:M | done (main 19c0649e, pushed 17 Nov 19:09 GMT; DEC-205) |
| M03-T26 | The Hub repairs broken drives on a schedule | sol | L | size:L, risk:high | todo |

## Acceptance criteria
### M03-T01 Prepare the import sources
- Rehearsal source: the existing private restored copy (store-copy pg18, loopback only), snapshot identity recorded. Beta source between windows: on-demand TeslaMate dumps restored into the private local copy (G, DEC-002); a fresh dump of the source TeslaMate happens only on G's instruction; no role, config or host change on TeslaMate's side.
- No write to TeslaMate or its host; credentials only through `op-cached`, never printed.
- repo: workspace
- verify: `test -s .plan/work/M03-T01/source.md`
- files: `.plan/work/M03-T01/**`

### M03-T02 Run the import rehearsal with parity and B0 measurements
- In the `hub/` checkout at a recorded sha, under the heavy-build lock: one cold run (fresh store, caches dropped as the receipt states) and three comparable warm runs (same build, source, store location and machine load band); phases, peak footprint, store and pack bytes, CPU; per-table row parity against the source.
- Receipt reports cold and warm figures separately, the warm median of three, and compares each with the signed ceilings in MASTER_PLAN Targets.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M03-T02/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M03-T02/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M03-T02 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M03-T02/**`, `~/dev/machine/records/teslatlas/hub-evidence/M03-T02/**`

### M03-T03 Land the storage cost fixes the targets force
- Only the G2-5 items the T02 receipt shows are needed to meet the import and memory ceilings (candidates: single serialisation, one stage and one pack verification, `temp_store=FILE` with a bounded cache); each has a focused test and a before-after warm median.
- Credential tables owned by M02-T04 and backup files owned by M06 are not touched.
- repo: hub
- verify: `cargo test --locked --lib storage`
- files: `src/storage/**` except `src/storage/db/maintenance.rs`, `src/storage/db/legacy_credentials.rs`, `src/storage/db/fleet_credentials.rs`, `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`

### M03-T04 Hand history between import and own collection
- The import records a cutoff; rows the Hub collected itself inside a window and rows imported before or after it never duplicate or drop a drive, charge or position; test `import_seam` covers window open, window close and handback to import. Runs after M02-T03.
- repo: hub
- verify: `cargo test --locked --lib import_seam`
- files: `src/import/**` except `src/import/source_db/incremental.rs`, `src/application/main/migration.rs`

### M03-T05 Make later imports incremental
- A later read-only import from a newer snapshot or the beta source adds only new or changed rows; one new or corrected drive does not rebuild or retransfer unchanged history; tests `import_incremental` and `rebuild_incremental`. Runs after T04 (same module).
- repo: hub
- verify: `cargo test --locked --lib import_incremental && cargo test --locked --lib rebuild_incremental`
- files: `src/import/source_db/incremental.rs`, `src/import/**`

### M03-T06 Review the import and storage changes
- Other-family review of T03 to T05 at a frozen hub commit; verdict approve or numbered gaps.
- repo: workspace
- verify: `test -s .plan/work/REV-M03-T03/result.md`
- files: `.plan/work/REV-M03-T03/**`

### M03-T07 Re-measure the import on the accepted build
- Repeats T02's protocol (one cold, three comparable warm, parity) on the build T06 approved, after every repair; receipt names that sha.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M03-T07/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M03-T07/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M03-T07 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M03-T07/**`, `~/dev/machine/records/teslatlas/hub-evidence/M03-T07/**`

### M03-T08 Accept the source TeslaMate schema 20261014120000 in the importer
- M03-T02 was refused on 12 November 2026: the restored source copy is at migration 20261014120000 and the importer accepts at most 20260808090000 (`UnreviewedMigration`, `src/import/source_db/schema.rs`). Review every difference between the reviewed schema and the copy's schema for the tables, columns, types, enums and constraints the importer reads, from the database itself (information_schema, catalogue queries, `schema_migrations` versions) and public release notes; no TeslaMate source or migration file is opened (DEC-070). Adjust the importer where a difference affects it, raise the accepted maximum to 20261014120000, keep refusing anything newer, and record the review in `docs/` beside the existing schema compatibility note.
- A focused test for the accepted version, for the still-refused newer version, and for each difference that affects the importer. Then one import start against the copy on 127.0.0.1:<port> passes the schema check (stop it after the check; the rehearsal is M03-T02).
- repo: hub
- verify: `cargo test --locked --lib source_db`
- Round 2 (review REV-M03-T08, three findings): source admission stays new-set only; verification of already published artefacts (witnesses, captures, packs) accepts each reviewed set by its own hash, count and maximum, so a store from an earlier import still verifies and can publish a successor; the CLI source check, its report fixtures, the import guidance and the Mac app's source-check parser name the new set and version together.
- files: `src/import/source_db/**`, `src/sync/**` and `src/application/main/**` and `src/runtime/operator/cli.rs` (source-set constants, reports and guidance only), `macos/TeslatlasHubApp/**` (source-check parser, its fixtures and tests), `docs/**` (schema compatibility and migration notes), `provenance-manifest.json`

### M03-T09 Cut the repeated passes in the importer that the CPU targets force
- G, 12 November 2026 (DEC-092): M03-T03 showed the storage module owns about 16 s of the finalising CPU; the miss (about 130 s user, 30 s system against the targets) sits in the importer. Land only the repeats `.plan/work/M03-T03/notes.md` names inside `src/import/source_db`, largest sampled cost first: stage rows serialised once instead of twice; the stage's integrity check, accounting and hash, and the projection-state spool's integrity check and semantic digest, computed once and carried forward wherever the bytes provably cannot change between the two points; the physical capture's second read of every position from the source only if the stage already holds identical values.
- No check is dropped where bytes could change between the two points, and no check at a trust boundary (admission, publication, verification of published artefacts) is removed. Row parity is unchanged; store rows and pack hashes are byte-identical on a fixture before and after; each landed item has a focused test.
- One warm import on the source copy before the RESULT, same method as M03-T02, with before-after figures in `.plan/work/M03-T09/notes.md` (figures only; raw output in `~/dev/machine/records/teslatlas/hub-evidence/M03-T09/`). An item with no measurable gain and any added risk is left out and named. The formal medians stay M03-T07.
- Not touched: `src/sync/**` and `src/storage/**` (the pack writer's repeats are in BACKLOG.md), credential tables, backup files, the accepted source set (DEC-087).
- repo: hub
- verify: `cargo test --locked --lib source_db`
- files: `src/import/source_db/**`, `provenance-manifest.json`

### M03-T10 Apply the import seam plan in the store
- Follow-up to M03-T04 (DEC-094), which built and tested the seam plan (`src/import/source_db/seam.rs`, branch `task/M03-T04-import-seam` at a046ff1, design in `.plan/work/M03-T04/notes.md`) but could not apply it: publication calls the plan, and the store keeps exactly the rows the plan assigns to each side, so rows the Hub collected inside a window and rows imported before or after it never duplicate or drop a drive, charge, position or charge sample.
- A source id that clashes with an id the Hub used is translated, not refused and not merged; the charge watermark and the position conflict rule follow the plan; the window high-water marks read the row id (M03-T04 risk, to confirm first).
- Tests through the real store path, not the plan alone: window open, window close and handback to import, a replay giving the same store, and a clashing id. No schema change without stopping to report it first (a schema change makes this risk:high).
- repo: hub
- verify: `cargo test --locked --lib import_seam && cargo test --locked --lib import_finalization`
- files: `src/storage/db/import_finalization.rs`, `src/storage/db/transaction_helpers.rs`, `src/storage/db/projection_helpers.rs`, `src/runtime/operator/authority.rs`, `src/import/source_db/seam.rs`, `src/import/source_db/seam/**`, `src/storage/db/tests/**` (seam tests only), `provenance-manifest.json`

<!-- Import seam, second design (DEC-099): M03-T04 and M03-T10 are superseded by M03-T11 to M03-T17; design `.plan/work/M03-SEAM-R3/design.md`. -->
### M03-T11 Schema v80: hub id range, seam links, collection coverage
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 6)
- Add schema v80 in one migration transaction: new `hub_ids.rs` (`HUB_ID_BASE` 1<<30, `HUB_ID_MAX` i32::MAX, `is_hub_id`, `next_hub_id` clamping to the base and refusing past the max with `HubIdError`), tables `import_seam_links` and `collection_coverage` (STRICT, columns as design section 2 and 3), and the guard: before any change refuse with `StoreError::PreSeamCollectedRows { table, count }` a store with any materialised id at or above `HUB_ID_BASE` or any materialised row absent from both import catalogues. Guard, tables and `user_version` commit together.
- Widen the credential format checks from exactly 79 to the range 79 to `SCHEMA_VERSION` (`credential_pairs.rs` 2396-2409 only; `credential_migration.rs`; `credential_migration/readers.rs`). Tests: `schema_v80_creates_both_tables`, `schema_v80_refuses_translated_rows`, `schema_v80_refuses_pre_seam_hub_rows_unchanged`, `schema_v80_restores_a_v79_backup`, `schema_v80_credentials_open_and_read_after_migration`, `schema_v80_reopen_is_idempotent`.
- Depends on: nothing (first task; Tier A, also goes to the other vendor in M03-T06). Must not touch: allocators, lifecycle, importer or seam planning (M03-T12 to M03-T17), and `credential_pairs.rs` outside lines 2396-2409.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/storage/db.rs`, `src/storage/db/migrations.rs`, `src/storage/db/hub_ids.rs` (new), `src/storage/db/collection_coverage.rs` (new), `src/storage/db/seam_links.rs` (new), `src/storage/db/credential_pairs.rs` (2396-2409 only), `src/storage/db/credential_migration.rs`, `src/storage/db/credential_migration/readers.rs`, `src/storage/db/tests/**`, `provenance-manifest.json`

### M03-T12 Hub ids allocated from the reserved range
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 1)
- Route every lifecycle and collector allocator through `next_hub_id`; `seed_imported_open_session_state` keeps inherited open-row ids and stops raising new-row cursors from import watermarks; `seed_lifecycle_ids_from_materialised` seeds from the Hub-range maximum over the store and `import_seam_links`; `StoreHighWater`, cost fill and efficiency, and terrain use `is_hub_id`; the importer refuses a source id at or above the base (`InvalidImportGeneration`, naming table and id).
- Tests: `collector_allocates_in_the_range_after_an_import`, `restored_lifecycle_cursors_below_the_range_are_raised`, `inherited_session_keeps_its_id_children_get_hub_ids`, `superseded_hub_id_is_never_reused`, `range_exhaustion_refuses`, `source_id_at_the_base_is_refused`, `cost_fill_and_efficiency_agree`, `terrain_boundary_uses_the_range`, `high_water_reads_the_range`.
- Depends on: M03-T11 (`hub_ids.rs`, `import_seam_links`); runs in parallel with M03-T13. Tier A (ids on the wire). Must not touch: schema, coverage, `seam.rs` planning.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/runtime/lifecycle/models.rs`, `src/runtime/lifecycle/drive_and_charge.rs`, `src/runtime/lifecycle/projection.rs`, `src/collection/collector/projection.rs`, `src/runtime/operator/authority.rs`, `src/storage/db/projection_helpers.rs`, `src/storage/db/geofences_and_terrain.rs` (bound line only), `src/storage/db/terrain_selection.rs`, the importer's id admission ((open in the design; the writer settles it and names it in the RESULT): design names no path for it; likely `src/import/source_db/importer.rs`)

### M03-T13 Collection coverage kept in the store
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 5)
- Write `collection_coverage` rows beside the ledger at window open and handback; coverage for a vehicle is the union of windows minus gaps whose `vehicle_id` is NULL or that vehicle. A window open in the store with no open window on this host (restore inside a window) is sealed per vehicle at that vehicle's last Hub-range row (`sealed = 'restore'`, `vehicle_ends_json`).
- Add `HubCoverage::for_store(connection: &Connection, vehicle: &str) -> Result<HubCoverage, SeamError>` replacing `for_database`; import admission mirrors a ledger handback the store lacks. Tests: `restore_keeps_the_cutoff`, `new_host_sees_the_cutoff`, `missing_store_handback_is_mirrored`, `restored_open_window_is_sealed_per_vehicle`, `coverage_subtracts_that_vehicles_gaps`.
- Depends on: M03-T11 (table); parallel with M03-T12. Must not touch: plan rules in `seam.rs` (only `for_store`), packs, sync. (open in the design; the writer settles it and names it in the RESULT): design gives no size for T13; M assumed.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/storage/db/collection_coverage.rs`, `src/collection/window/controller.rs`, `src/collection/window/supervisor.rs` ((open in the design; the writer settles it and names it in the RESULT): confirm directory), `src/runtime/operator/admission.rs`, `src/import/source_db/seam.rs` (`for_store` only)

### M03-T14 The pure seam plan
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 7)
- Implement `plan_seam(coverage, hub, source, links) -> SeamPlan` in `seam.rs`, replacing the T04 `plan_session_class` and `plan_seam`: children by instant only inside or outside coverage; sessions per overlap group with the extent rule, links first, abutting sessions staying two groups, kept children of a losing parent moving to the winner containing their instant else the nearest (bounds widen only), inherited open session rule, loser handling and the stale rule (design section 4).
- Rewrite the 6 T04 plan tests against the new rules. Tests: `plan_source_covering_hub_wins_across_an_edge`, `plan_hub_wins_inside_coverage`, `plan_neither_covers_longer_wins_children_move`, `plan_abutting_handover_keeps_both`, `plan_inherited_row_kept_when_hub_saw_more`, `plan_link_survives_time_correction`, `plan_source_deletes_a_skipped_id`, `plan_is_deterministic`.
- Depends on: M03-T13 (`HubCoverage::for_store`). Pure: no store writes. Must not touch: `transaction_helpers.rs`, `import_finalization.rs`, packs.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/import/source_db/seam.rs`, `src/import/source_db/seam/**`

### M03-T15 Drives and positions applied in the store
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 9)
- Apply the plan for drives and positions in the store: remove `TRANSLATED_ID_BASE`, `translated_id`, `is_translated_id`, sticky translation, the translated-position path and the digest and time ownership test (`transaction_helpers.rs:458-472`); ownership by `is_hub_id`; losers written to `import_seam_links` with tombstones for Hub losers.
- Replace `projection_state.rs:570`'s test by `import_seam_source_id_at_the_base_is_refused`. Tests: `replay_after_a_clash_keeps_every_drive`, `drive_across_a_window_edge_is_stored_once`, `inherited_drive_closed_earlier_by_source_keeps_hub_positions`, `standalone_positions_inside_coverage_are_the_hubs`, `source_time_correction_after_a_skip`, `publishing_between_two_windows`, `restore_then_import`.
- Depends on: M03-T12 and M03-T14. Must not touch: charges and charge samples (M03-T17), importer pack ordering (M03-T16). (open in the design; the writer settles it and names it in the RESULT): design gives no size or risk tag for T15; L and risk:high assumed from the sol-class store change, confirm.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/storage/db/transaction_helpers.rs`, `src/storage/db/import_finalization.rs`, `src/storage/db/seam_links.rs`, `src/storage/db/tests/projection_state.rs`

### M03-T16 The plan ahead of the packs, one head
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 6)
- The importer computes and applies the plan before writing packs; publication recomputes it and refuses on a digest mismatch (`ImportGenerationConflict`); packs carry planned source rows only, sync carries Hub-range rows and tombstones, all under one head (`import_finalization.rs:1836-1850`); every advertised head is tested (F9); the parity report counts seam-skipped rows.
- Tests: `sync_ids_against_pack_ids`, `skipped_source_drive_is_not_in_the_pack`, `every_advertised_head_lists_each_session_once` (fresh and existing client), `parity_accounts_for_seam_skipped_rows`, `plan_digest_mismatch_refuses`, `unplanned_publication_paths_refuse`.
- Depends on: M03-T15. Must not touch: the plan rules (M03-T14), charges (M03-T17), `hub-sync-v1@1.4.0` wire format. (open in the design; the writer settles it and names it in the RESULT): design gives no size or risk tag for T16; L and risk:high assumed (Tier A network/schema surface), confirm.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/import/source_db/importer.rs`, `src/storage/db/import_finalization.rs`, `src/import/source_db/seam.rs`, `src/storage/db/observations_and_lifecycle.rs`

### M03-T17 Charges and charge samples through the seam
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 5)
- Apply the plan to charges (sessions) and charge samples (children by instant): remove `seam_charge_import_bound`; charge sessions follow the extent rule and links; inherited charge closed earlier by the source keeps Hub samples.
- Tests: `charge_across_an_edge_is_stored_once`, `charge_inside_a_window_is_the_hubs`, `inherited_charge_closed_earlier_keeps_hub_samples`, `charge_samples_follow_the_instant_rule`, `replay_after_a_window_keeps_every_charge`.
- Depends on: M03-T16. Must not touch: drive and position paths (M03-T15) or pack head logic (M03-T16). (open in the design; the writer settles it and names it in the RESULT): design gives no size for T17; M assumed.
- repo: hub
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: `src/import/source_db/importer.rs`, `src/storage/db/import_finalization.rs`, `src/storage/db/transaction_helpers.rs`, `src/import/source_db/seam.rs`

### M03-T05 addendum (DEC-099)
- M03-T05 runs after M03-T17 and follows the revised seam design, which adds to its block above:
- (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section 2)
- DEC-103 (12 November 2026) replaces the design's base replacement: the stop rule fired (3ee6bfe proves live spans are bound to the import base). Once a vehicle has seam history its base is never replaced: a later import that would need a new base (pack capacity exhausted) is refused with a clear operator-visible error that names the cause and leaves the store, the packs and the published head unchanged; the frozen profile is untouched. The guard at `import_finalization.rs` stays.
- Tests: `import_incremental`, `rebuild_incremental` (the block above), and `import_seam_base_replacement_after_a_window_is_refused_clearly` (the refusal names the cause; nothing changed; a later import that fits still succeeds). The writer also writes `.plan/work/M03-T05/design-addendum.md` (at most 40 lines) stating the corrected rule for the design.
- Depends on: M03-T17 (final position and charge semantics). Must not touch: the plan or id range. This block replaces the older M03-T05 text where they differ; (open in the design; the writer settles it and names it in the RESULT): design lists no files for T05; the existing M03-T05 block's files line applies.
- verify: `scripts/dev/run.sh hub cargo check --locked --tests && scripts/dev/run.sh hub cargo test --locked --lib import_seam`
- files: (open in the design; the writer settles it and names it in the RESULT): design names only `src/storage/db/import_finalization.rs` (lines 2806-2815) for T05; take the rest from the existing M03-T05 block

### M03-T18 Seam repair, store side: refusal before any change, open-drive positions, inherited ownership
- DEC-114. On top of the seam stack tip `task/M03-T05-incremental-import` efd3c48. Closes, each with the regression test the review names, the blocking findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T11/result.md` (finding 1) and `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T15/result.md` (findings 1 and 2).
- A store that the seam guard refuses is refused before anything in it is changed, the credential schema repair included; two attempts leave version, schema and every row unchanged.
- Positions of a drive that is still open when the window is handed back take part in the seam: every in-window Hub position survives exactly once under the winning drive, a replay changes nothing, and the same holds after a restore (restored coverage includes their instants).
- A drive kept because the Hub inherited it stays recognised as inherited on every later plan, with or without Hub-range positions, in the store planner and in the planner ahead of the packs; a replay leaves its stored row and mutation journal unchanged.
- Second part (same defect classes, found by the author of the first part): charges and charge samples get the same two guarantees as drives and positions. A charge still open when the window is handed back takes part in the seam with its samples (each in-window Hub sample survives exactly once under the winning charge, replay and restore included), and an inherited charge that is kept stays recognised as inherited on every later plan in both planners.
- Schema v80 is not landed, so it may be amended inside v80 if a finding needs it, keeping every guard of M03-T11; no v81.
- repo: hub
- verify: `cargo test --locked --lib seam_repair_store && cargo test --locked --lib import_seam_schema`
- files: `src/storage/db/migrations.rs`, `src/storage/db/credential_migration.rs` (call order only), `src/storage/db/transaction_helpers.rs`, `src/storage/db/**` (seam, coverage and restore seal only), `src/import/source_db/**` (the seam planner only), `src/storage/db/tests/**`, `docs/**` (only where the changed behaviour is described), `provenance-manifest.json`

### M03-T19 Seam repair, pack side: 1.4 route, position remaps, retained drives, one publication
- DEC-114. On top of M03-T18. Closes, each with the regression test the review names, the four blocking findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T16/result.md`.
- The negotiated `hub-sync-v1@1.4.0` publication carries the same seam decisions and the kept Hub rows as the legacy successor, or that route refuses clearly while it is unplanned; tested through the packs actually served to a fresh and an existing client.
- When the planned published form of an already packed position changes (its parent drive is skipped or replaced, or it moves into coverage), clients receive the remap or the tombstone, whether or not the raw source row changed; an unchanged replay then publishes nothing.
- A source deletion never tombstones a drive the seam retains; its surviving form stays deliverable.
- Seam mutations and their replacement packs become visible to clients together in the final publication; a pack-write failure, a crash or a refused finalisation leaves the previous complete session in sync.
- `importer.rs` is near the 3000-line layout limit: new code goes into submodules.
- repo: hub
- verify: `cargo test --locked --lib seam_repair_packs`
- files: `src/import/source_db/importer.rs`, `src/import/source_db/importer/**`, `src/import/source_db/**` (publication and planner), `src/sync/**` or the pack publisher only where finding 1 or 4 requires it, their tests, `docs/**` (only where the changed behaviour is described), `provenance-manifest.json`

### M03-T20 Handback closes open sessions; promotion takes the phase from the final state
- On top of M03-T19. Closes both findings of the Codex re-check `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/result.md`, each with the regression test it names.
- Finding 1 (blocking): after promotion the activity phase is decided from the final retained and imported session state, never by restoring the previous phase; a Hub charge left open at handback followed by an import with a newer open drive ends with the drive adopted, the charge samples surviving once, and the persisted and served activity `Driving` on both publications.
- Finding 2: when coverage is handed back (window expiry, operator close, and the restored-window sealing), open drives and charges are closed at their last evidence through the lifecycle, so a session open at handback reaches materialisation, sync and the packs exactly once even if the Hub never collects again; tested mid-drive and mid-charge with later disjoint imports, repeated, and after a restore.
- A window that is still open closes nothing; a local write already under way may finish as DEC-097 allows.
- repo: hub
- verify: `cargo test --locked --lib seam_repair_handback && cargo test --locked --lib seam_repair_store`
- files: `src/storage/db/transaction_helpers.rs` (promotion phase only), `src/runtime/lifecycle/**` (closing at last evidence), `src/collection/window/controller.rs`, `src/runtime/operator/admission.rs`, `src/storage/db/collection_coverage.rs` (restore sealing), their tests, `docs/operations/collection-windows.md` (the handback paragraph), `provenance-manifest.json`

### M03-T21 The negotiated 1.4 route carries the seam, so the App keeps syncing after a window
- DEC-117. On top of M03-T20. M03-T19 refuses the negotiated `hub-sync-v1@1.4.0` physical route for a vehicle with the seam; the App offers only 1.4.0 with schema 2.2 and has no fallback (`/Users/owner/dev/source/teslatlas-service/app/.plan/work/EXPL-APP-SYNC-14/result.md`), so that refusal stops the App. This task closes finding 1 of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T16/result.md` its first way.
- For a vehicle with imported history and Hub-collected data, the 1.4 physical target is planned with the same seam decisions and the kept Hub rows before publication: a fresh 1.4 client bootstraps, and an existing 1.4 client with a 2.2 base takes changes-since, and both end with exactly the winning drives, charges and their children that the store holds; an unchanged replay publishes nothing; the guarantees of M03-T19 findings 2 to 4 (remaps and tombstones, retained sessions, one publication) hold on this route too.
- Tested through the packs actually served to a fresh and to an existing 1.4 client after a window, for drives with positions and charges with samples, and after a second import.
- The refusal of M03-T19 remains only for a vehicle whose 1.4 target cannot be planned, and says so clearly. No change to the sync profile wire format or to the schema beyond v80; if either is needed, stop after the design and report.
- Also closes the two findings the Codex re-check `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/result.md` left open. Its finding 1: the snapshot-pack resolver and the changed-set resolver of the physical route apply the same vehicle seam check as the control head, so a client holding an older manifest or receipt cannot download source-only packs for a vehicle with the seam; a vehicle without the seam is served exactly as before. Its finding 2: the candidate-parent set is taken from all source sessions and the seam plan, transitive overlap members included, before unchanged child payloads are discarded; the regression is the review's exact case (source drive B from -15 to +5 with a position at -10, then coverage with Hub drive H from +10 to +60 and source drive A from 0 to +20), for drives with positions and for charges with samples, asserting the right parents and the removal at once on a fresh and on an existing client and no delayed change on an unchanged replay through the fingerprint path.
- One test exercises the journal comparison inside finalisation directly (the re-check found the existing refusal test exits before it).
- repo: hub
- verify: `cargo test --locked --lib seam_physical_route && cargo test --locked --lib seam_repair_packs`
- files: `src/storage/db/physical_v3_admission.rs`, `src/import/source_db/importer.rs`, `src/import/source_db/importer/**`, `src/import/source_db/**` (publication and planner), `src/storage/db/import_seam_publication.rs`, `src/sync/**` or the 1.4 pack publisher where the target is built, their tests, `docs/guides/api.md`, `docs/architecture/overview.md`, `provenance-manifest.json`

### INT-B10 Integrate the seam stack (M03-T11 to M03-T21) onto Hub main
- DEC-136. A new branch `task/INT-B10-seam-integration` from Hub `main` merges `task/M03-T21-seam-into-1-4-route` (8cb9a7c, which carries M03-T11 to M03-T20 and the M03-T05 and M03-INT commits below it); conflicts are resolved keeping both sides' intent (main carries the backup line M06-T08 to T16 and M02-T22, M02-T23); no behaviour change beyond the two lines' own.
- `cargo check --locked --tests` is clean; the focused seam and window verifies pass once; the full suite runs once per integrated batch (lead).
- repo: hub
- verify: `cargo test --locked --lib seam -- --test-threads 3 && cargo test --locked --lib collection::window -- --test-threads 3 && cargo test --locked --lib backup -- --test-threads 3`
- files: merge resolution only, in any file the two lines both touch

### M03-T22 A window's data reaches the App without another import
- DEC-136, DEC-137; design `.plan/work/M03-T22/design-r1.md` section "Corrected design" (it replaces design-r4 Finding 1); closes REV-CX-M03-T21 finding 1. Beta imports come from on-demand TeslaMate dumps (M03-T01), so no import runs between windows.
- At import publication the sealed raw physical stage and the import's source sessions are kept per vehicle under the packs directory (digests in hub_metadata, replaced on each import, pruned with the head, bounded by the stage limits; no schema change).
- A recorded planned 1.4 head is served only while the vehicle's coverage digest equals the one it was planned with; otherwise a clear refusal, never stale data.
- After a handback (supervisor and operator close, via `src/runtime/operator/authority.rs`, and once at service start), under the publication gate: the seam is planned from the kept source sessions and the new coverage; when the plan restates no source row it is applied in one store transaction and the 1.4 head is published from the kept stage with the new pack plan; when it restates a source row nothing is applied and the refusal holds until the next import. The next import of an unchanged source publishes no new 1.4 head (Unchanged).
- Tests through the packs served to a fresh and to an existing 1.4 client: after a first and after a second window, drives with positions and charges with samples collected in the window arrive with no import in between; an unchanged replay gives Unchanged; a forced failure after the store commit leaves the head refused and the rerun serves the new head; the restating case refuses.
- repo: hub
- verify: `cargo test --locked --lib seam_physical_route -- --test-threads 3 && cargo test --locked --lib seam_repair_handback -- --test-threads 3 && cargo test --locked --lib seam_repair_packs -- --test-threads 3`
- files: the M03-T21 files line, plus `src/collection/window/**`, `src/storage/db/physical_v3_admission.rs`, `src/runtime/operator/authority.rs`, `src/runtime/lifecycle/projection.rs`, `src/storage/db/collection_coverage.rs` and their tests

### M03-T23 A first import onto a Hub that already collected in windows is accepted
- DEC-149. G's real Hub (main 24a43dd): set up as a new installation, signed in, collected in Windows 1 and 2. Its catalogue has 1 `sources` row (`owner_api_compat`), 1 `sync_bases`, 1 `v2_base_bindings`, 0 `import_generations`, no import projection state. `migrate --online-snapshot --history-only --accept-schema-evidence` (config temporarily `interval_seconds = 0` and `[collector.legacy_auth] enabled = false`; source a read-only restored TeslaMate copy, schema 20261014120000, car 1, 11.89 M positions) is refused: "existing source database direct-import base cannot be proved unchanged; rebase_required" (`src/import/source_db/importer.rs` around 933: `prior_v2_head` present, no projection state, `legacy_source_db_direct_bridge_is_eligible` false).
- The design says a first import after windows is supported (DEC-103: the import base is never replaced after a window; M03-T21/M03-T22 seam). Make that true: the first history import onto a Hub whose V2 head came only from window collection is accepted; history before the window data is published; the window data is kept and still reaches the App; nothing is replaced or lost; a second import later is the normal successor path. A Hub whose V2 head came from an earlier direct import keeps today's `rebase_required` guard.
- If history-only import on a signed-in Hub truly needs the login path disabled in config, say so in the RESULT and keep that rule; do not weaken the credential fence.
- Tests: a fixture Hub with window-only data then a first import (accepted, window rows kept, history published, App sync sees both); the existing rebase_required case for a legacy direct-import base still refused.
- repo: hub
- verify: `cargo test --locked --lib import -- --test-threads 3` and the seam tests named by M03-T21/M03-T22
- files: `src/import/**`, `src/storage/db/**` (import finalisation and bridge eligibility) and their tests



### M03-T24 One-transaction window rebind, the 2.1 range in the 2.2 rebase hint, and import source files under 3000 lines
- DEC-151 follow-up: the window rebind and its seam publish in one catalogue transaction (merge base and successor finalisation; plan the seam against the uncommitted rebind), so an interruption leaves either the old window lineage or the complete new one; a hard-interruption test proves it at each step.
- REV2-CX-M03-T23: the 2.2 rebase hint honours a 2.1-only requested range before offering migration, so the client's retry is valid; a test covers it.
- End-to-end coverage of the production two-pass import orchestration (the fixture route the existing tests use; the PostgreSQL corpus test stays ignored).
- `scripts/verify-repository-layout.py` passes: split `src/import/source_db/importer.rs` and `src/storage/db/import_finalization.rs` into submodules (`src/storage/data_recovery.rs` is split by M06-T19) below 3000 lines with no behaviour change.
- repo: hub
- verify: `python3 scripts/verify-repository-layout.py && cargo check --locked --tests && cargo test --locked --lib import -- --test-threads 3 && cargo test --locked --lib hub_sync -- --test-threads 3`
- files: `src/import/**`, `src/storage/db/import_finalization.rs` and a new `src/storage/db/import_finalization/**`, `src/api/server/hub_sync_v1.rs` and `src/api/server/hub_sync_v1/**` (rebase hint only), and their tests


### M03-T25 The import works with a source that holds broken drives
- G, 17 November 2026 (DEC-191): the broken drives in TeslaMate are kept, because other users have them too, and the import must work with them. A broken drive is a row with no end, one position and no distance, left when the source logger lost and regained the car's live stream; the owner's database has 31 from 14 November (in the copy of 15 November) and 52 from 17 November.
- Established from the code and from the real copy: what the import does with such rows today (admitted, skipped, refused, or shown as drives), what the phone app would then show, and whether the per-table parity and the import's own checks still hold with them present.
- The import neither fails nor shows a broken row as a drive of its own; its positions are not lost; the import report says how many such rows the source holds. Tests with a synthetic source that has the same shape (a run of unclosed one-position rows followed by the real drive).
- A proposal for M03-T26: how the Hub could repair them on a schedule (what is merged into what, what is left alone, how it is undone).
- repo: hub
- verify: `cargo test --locked --lib broken_drive`
- files: the import's reading, staging and projection of drives and positions, and their tests

### M03-T26 The Hub repairs broken drives on a schedule
- G, 17 November 2026 (DEC-191): "in the hub, we could have a implementation which fixes these every month or so". Design first, from the proposal of M03-T25: which rows count as broken, what a repair does (for example joining a run of fragments to the drive they belong to), what it never touches (drives the Hub collected itself, anything a person edited), how often it runs and how it is seen and undone.
- Not dispatchable until the design is written and its acceptance criteria and verify command replace this block.
- repo: hub