# INT-B9 notes

## Merges
- 3e8e6e8: merge of task/M06-T15-catalogues-staging-retention-repair (17f7cf1), no conflict.
- a915c24: merge of task/M06-T16-restore-rekeys-physical-state (6d456ce). Conflicts, both intents kept:
  - src/storage/data_recovery/tests.rs: module lines m06_t14, m06_t14_seams (T15 line) and m06_t16 all kept.
  - docs/operations/backup-and-recovery.md: T16's physical re-signing paragraph, then T15's staging-folder
    paragraph; the closing sentence takes T16's wording ("A backup without any signed sync state ...").

## Table comparison (M06-T16 notes "Tables with signed state" against the merged schema, a915c24)
Method: every CREATE TABLE in src/storage/db/schema_floor.sql, src/storage/db/migrations.rs (and the other
non-test CREATE TABLE sites), columns holding a signature, cursor, signed manifest or a receipt id.

Covered by M06-T16 (re-signed, renamed, re-issued or deleted): sync_manifests.manifest_json,
sync_retired_lineages.manifest_json, sync_heads.terminal_cursor, packs/noop/*,
pending_physical_v3_admissions and retained_physical_v3_admissions (manifest_json, manifest_sha256,
receipt_id), retained_physical_v3_packs.receipt_id, physical_v3_delta_transitions (receipt_json,
base/target_receipt_id, base/target_manifest_signed_sha256), physical_v3_delta_packs.target_receipt_id,
prepared_map_months (artifact_id, input_receipt_id, receipt_json, pack_sha256, compressed_bytes).

Checked and not in scope (no signature, no physical receipt id):
- prepared_map_months.input_manifest_id: the snapshot id (src/sync/prepared_map.rs:682), unchanged at restore.
- pending_physical_v3_packs: keyed by snapshot id.
- sync_bases (packs_json = chunk list), sync_deltas (pack_json = LineageDelta: sequences, chain and pack
  digests, TransportPack; src/api/protocol.rs:593), sync_live_delta_spans, sync_retired_lineage_packs,
  sync_packs, v2_base_bindings: digests only, no signature or cursor.
- credential_refresh_attempts, fleet_refresh_receipt_bindings, legacy_refresh_receipt_bindings
  (receipt_id) and stream_session_receipts.unsubscribe_receipt_id: Tesla outbound-request ledger ids, not
  sync receipts.
- paired_devices, paired_device_token_grace (sealed_successor), device_vehicle_grants, pairing_challenges:
  emptied by restore (src/storage/data_recovery.rs:1117-1121).
- credential_key_usage.key_id: credential-vault key usage, outside the cursor key.
- backup_pack_pins, backup_runs (new on this line): pack sha256 and backup generation only.
Result: no table holding a signature or a physical receipt id is left un-re-keyed at restore.
Limit: catalogue tables only; on-disk physical pack bytes were taken from M06-T16's notes (keyed by
snapshot id), not re-derived.

## Lead close-out (14 November, after the restart)
- lib rerun of the two CT62 tests on dfafa34: 2 passed (logs/lib-rerun3.log).
- Full AppKit suite on dfafa34: 789 passed, 8 failed, 1 skipped. All 8 are DevelopmentEventLogTests with NSPOSIXErrorDomain 5 (EIO); the batch changes nothing under macos/, so not caused by it: environment after the restart, to BACKLOG.
- The three Fleet listener tests need 127.0.0.1:8080 free; they run once while the installed service is stopped for the app swap.
- Landed: local main and the stack branch fast-forwarded to dfafa34.
