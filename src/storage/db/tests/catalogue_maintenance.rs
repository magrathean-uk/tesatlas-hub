// SPDX-License-Identifier: AGPL-3.0-only

//! M08-T29: the storage census counts pack files by class and the bytes no
//! reference, download, recovery path or backup pin needs, and reclamation
//! removes exactly those bytes, resumably, leaving every kept pack unchanged.

use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const SOURCE: &str = "storage-census";
const GRACE: i64 = RETIRED_LINEAGE_PACK_DELETE_GRACE_MS;
const RETENTION: i64 = RETIRED_LINEAGE_PACK_RETENTION_MS;

#[test]
fn journal_prune_finishes_a_full_protected_range_without_repeating_it() {
    let (_temporary, store) = try_test_store().expect("store");
    let mut db = store.open().expect("catalogue");
    let vehicle = Uuid::from_u128(41).to_string();
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)", [],
    ).expect("source");
    db.execute(
        "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
         VALUES (?1, 'synthetic-source', ?1, 0, 0)", [&vehicle],
    ).expect("vehicle");
    db.execute(
        "WITH RECURSIVE revisions(n) AS (
             SELECT 1 UNION ALL SELECT n + 1 FROM revisions WHERE n < ?2
         )
         INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         SELECT ?1, n, CASE WHEN n % 2 = 0 THEN 'drive' ELSE 'charge' END,
                n, 1, 'upsert', '{}', 1 FROM revisions",
        params![vehicle, SYNC_JOURNAL_PRUNE_ROWS],
    ).expect("protected journal");

    let mut cursor = JournalPruneCursor::default();
    let first_calls = std::cell::Cell::new(0);
    let first_cancelled = || { first_calls.set(first_calls.get() + 1); false };
    assert_eq!(prune_published_sync_mutations_from(
        &mut db, SYNC_JOURNAL_PRUNE_BATCH, &first_cancelled, &mut cursor,
    ).expect("full pass"), 0);
    assert_eq!(first_calls.get(), 50, "the real budget contains fifty batches");

    // Count the complete pass, including any unnecessary requeued batches.
    let calls = std::cell::Cell::new(0);
    let cancelled = || { calls.set(calls.get() + 1); false };
    assert_eq!(prune_published_sync_mutations_from(
        &mut db, SYNC_JOURNAL_PRUNE_BATCH, &cancelled, &mut cursor,
    ).expect("end of saved range"), 0);
    assert_eq!(calls.get(), 1, "one empty range must not requeue");
    let protected: i64 = db.query_row(
        "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1", [&vehicle], |row| row.get(0),
    ).expect("protected count");
    assert_eq!(protected, SYNC_JOURNAL_PRUNE_ROWS);

    // A later mutation, even unpublished, makes the old charge eligible.
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, ?2, 'charge', 1, 1, 'upsert', '{}', 0)",
        params![vehicle, SYNC_JOURNAL_PRUNE_ROWS + 1],
    ).expect("newer mutation");
    for _ in 0..3 {
        prune_published_sync_mutations_from(
            &mut db, SYNC_JOURNAL_PRUNE_BATCH, &|| false, &mut cursor,
        ).expect("revisit eligible row");
        let old: i64 = db.query_row(
            "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1 AND revision = 1",
            [&vehicle], |row| row.get(0),
        ).expect("old charge count");
        if old == 0 { break; }
    }
    let counts: (i64, i64) = db.query_row(
        "SELECT count(*) FILTER (WHERE revision = 1), count(*) FILTER (WHERE revision = ?2)
           FROM sync_mutations WHERE vehicle_id = ?1",
        params![vehicle, SYNC_JOURNAL_PRUNE_ROWS + 1], |row| Ok((row.get(0)?, row.get(1)?)),
    ).expect("charge counts");
    assert_eq!(counts, (0, 1), "revisit the old charge and keep its unpublished replacement");
}

#[test]
fn journal_prune_revisits_published_entities_superseded_after_a_full_budget() {
    for live_span in [false, true] {
        let (_temporary, store) = try_test_store().expect("store");
        let mut db = store.open().expect("catalogue");
        let vehicle = Uuid::from_u128(1).to_string();
        let other = Uuid::from_u128(2).to_string();
        db.execute(
            "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
             VALUES ('synthetic-source', 'synthetic', 1, 0)", [],
        ).expect("source");
        for id in [&vehicle, &other] {
            db.execute(
                "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
                 VALUES (?1, 'synthetic-source', ?1, 0, 0)", [id],
            ).expect("vehicle");
        }
        db.execute(
            "INSERT INTO sync_mutations
                 (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
             VALUES (?1, 1, 'drive', 1, 1, 'upsert', '{}', 1),
                    (?1, 2, 'charge', 2, 1, 'upsert', '{}', 1),
                    (?2, 1, 'position', 1, 1, 'upsert', '{}', 1)",
            params![vehicle, other],
        ).expect("published journal");
        let mut cursor = JournalPruneCursor::default();
        assert_eq!(prune_published_sync_mutations_from(
            &mut db, SYNC_JOURNAL_PRUNE_ROWS, &|| false, &mut cursor,
        ).expect("spend budget on protected rows"), 0);
        assert_eq!(cursor.after.get(&vehicle), Some(&(2, 2, None)));

        db.execute(
            "INSERT INTO sync_mutations
                 (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
             VALUES (?1, 3, 'drive', 1, 1, 'upsert', '{}', 1),
                    (?1, 4, 'charge', 2, 1, 'upsert', '{}', 1),
                    (?1, 5, 'position', 3, 1, 'upsert', '{}', 0)", [&vehicle],
        ).expect("newer mutations");
        if live_span {
            let digest = "a".repeat(64);
            db.execute(
                "INSERT INTO sync_deltas(vehicle_id, from_sequence, to_sequence, parent_chain_digest,
                    chain_digest, pack_digest, pack_json) VALUES (?1, 0, 1, ?2, ?2, ?2, X'7B7D')",
                params![vehicle, digest],
            ).expect("delta");
            db.execute(
                "INSERT INTO sync_live_delta_spans(vehicle_id, from_sequence, to_sequence,
                    from_revision, to_revision, pack_digest) VALUES (?1, 0, 1, 2, 2, ?2)",
                params![vehicle, digest],
            ).expect("live span");
        }
        let removed = prune_published_sync_mutations_from(
            &mut db, SYNC_JOURNAL_PRUNE_BATCH, &|| false, &mut cursor,
        ).expect("resume and revisit with spare budget");
        assert_eq!(removed, if live_span { 2 } else { 3 });
        let revisions: Vec<i64> = db.prepare(
            "SELECT revision FROM sync_mutations WHERE vehicle_id = ?1 ORDER BY revision",
        ).expect("revision query").query_map([&vehicle], |row| row.get(0))
            .expect("revisions").collect::<Result<_, _>>().expect("revision rows");
        assert_eq!(revisions, if live_span { vec![2, 3, 4, 5] } else { vec![3, 4, 5] });
        let other_count: i64 = db.query_row(
            "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1", [&other], |row| row.get(0),
        ).expect("other vehicle count");
        assert_eq!(other_count, 0, "the other vehicle gets its turn");
        if live_span {
            db.execute("DELETE FROM sync_deltas WHERE vehicle_id = ?1", [&vehicle]).expect("retire span");
            assert_eq!(prune_published_sync_mutations_from(
                &mut db, SYNC_JOURNAL_PRUNE_BATCH, &|| false, &mut cursor,
            ).expect("reclaim after span retirement"), 1);
        }
    }
}

#[test]
fn journal_prune_revisits_a_published_drive_superseded_by_rebind() {
    let (_temporary, store) = try_test_store().expect("store");
    let mut db = store.open().expect("catalogue");
    let vehicle = Uuid::from_u128(43).to_string();
    let drive = crate::db::hub_ids::HUB_ID_BASE;
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)", [],
    ).expect("source");
    db.execute(
        "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
         VALUES (?1, 'synthetic-source', ?1, 0, 0)", [&vehicle],
    ).expect("vehicle");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'drive', ?2, 1, 'upsert', '{}', 1),
                (?1, 2, 'position', 2, 1, 'upsert', '{}', 0)",
        params![vehicle, drive],
    ).expect("original journal");
    let mut cursor = JournalPruneCursor::default();
    let calls = std::cell::Cell::new(0);
    let cancelled = || { let n = calls.get(); calls.set(n + 1); n > 0 };
    assert_eq!(prune_published_sync_mutations_from(&mut db, 1, &cancelled, &mut cursor)
        .expect("pass protected drive"), 0);
    assert_eq!(calls.get(), 2);

    // Rebind publishes the old pending rows and journals the retained Hub
    // drive with its new car id, initially unpublished, at the next revision.
    db.execute(
        "UPDATE sync_mutations SET published = 1, claimed_until_ms = 0
          WHERE vehicle_id = ?1 AND published = 0", [&vehicle],
    ).expect("supersede pending rows");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 3, 'drive', ?2, 2, 'upsert', '{}', 0)",
        params![vehicle, drive],
    ).expect("rebound drive");
    for _ in 0..2 {
        prune_published_sync_mutations_from(&mut db, 2, &|| false, &mut cursor)
            .expect("revisit rebound drive");
    }
    let revisions: Vec<i64> = db.prepare(
        "SELECT revision FROM sync_mutations WHERE vehicle_id = ?1 ORDER BY revision",
    ).expect("revision query").query_map([&vehicle], |row| row.get(0))
        .expect("revisions").collect::<Result<_, _>>().expect("revision rows");
    assert_eq!(revisions, vec![3], "reclaim the old published drive and retain its replacement");

    // Visit the pending revision in the second batch, then advance past it.
    db.execute("DELETE FROM sync_mutations WHERE vehicle_id = ?1", [&vehicle]).expect("clear journal");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 1),
                (?1, 2, 'position', 2, 1, 'upsert', '{}', 0),
                (?1, 3, 'position', 3, 1, 'upsert', '{}', 1),
                (?1, 4, 'position', 4, 1, 'upsert', '{}', 1)", [&vehicle],
    ).expect("later pending marker");
    let mut cursor = JournalPruneCursor::default();
    let calls = std::cell::Cell::new(0);
    let cancelled = || { let n = calls.get(); calls.set(n + 1); n >= 3 };
    assert_eq!(prune_published_sync_mutations_from(&mut db, 1, &cancelled, &mut cursor)
        .expect("visit three batches"), 2);
    assert_eq!(calls.get(), 4, "cancel after the batch following the pending marker");

    let mut still_pending = cursor.clone();
    let calls = std::cell::Cell::new(0);
    let count_calls = || { calls.set(calls.get() + 1); false };
    assert_eq!(prune_published_sync_mutations_from(&mut db, 1, &count_calls, &mut still_pending)
        .expect("finish with marker pending"), 1);
    assert_eq!(calls.get(), 2, "finish the last batch and empty range without requeue");

    db.execute("UPDATE sync_mutations SET published = 1 WHERE vehicle_id = ?1 AND revision = 2", [&vehicle])
        .expect("publish visited marker");
    let calls = std::cell::Cell::new(0);
    let count_calls = || { calls.set(calls.get() + 1); false };
    assert_eq!(prune_published_sync_mutations_from(&mut db, 1, &count_calls, &mut cursor)
        .expect("restart after publication"), 1, "reclaim the visited marker in the same sweep");
    assert_eq!(calls.get(), 3, "finish the saved range, revisit the marker, then finish");
}

#[test]
fn service_reclaim_advances_past_protected_journal_rows_and_wraps() {
    let (temporary, store) = try_test_store().expect("store");
    let first = Uuid::from_u128(1).to_string();
    let second = Uuid::from_u128(2).to_string();
    let db = store.open().expect("catalogue");
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)",
        [],
    ).expect("source");
    for vehicle in [&first, &second] {
        db.execute(
            "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
             VALUES (?1, 'synthetic-source', ?1, 0, 0)",
            [vehicle],
        ).expect("vehicle");
    }
    // Revision 1 is published only after the first pass has gone past it.
    // Every drive and charge in the prefix is the newest for its entity.
    db.execute(
        "WITH RECURSIVE revisions(n) AS (
             SELECT 1 UNION ALL SELECT n + 1 FROM revisions WHERE n < ?2
         )
         INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         SELECT ?1, n + 1, CASE WHEN n % 2 = 0 THEN 'drive' ELSE 'charge' END,
                n, 1, 'upsert', '{}', 1 FROM revisions",
        params![first, SYNC_JOURNAL_PRUNE_ROWS],
    ).expect("protected prefix");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 0),
                (?1, ?3 + 2, 'position', 2, 1, 'upsert', '{}', 1),
                (?1, ?3 + 3, 'position', 3, 1, 'upsert', '{}', 0),
                (?2, 1, 'position', 1, 1, 'upsert', '{}', 1)",
        params![first, second, SYNC_JOURNAL_PRUNE_ROWS],
    ).expect("positions");
    let count = |vehicle: &str, revision: i64| -> i64 {
        db.query_row(
            "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1 AND revision = ?2",
            params![vehicle, revision],
            |row| row.get(0),
        ).expect("row count")
    };

    let _ = store.reclaim_storage_if_due_at(true, 1_000, &|| true).expect("cancelled reclaim");
    assert_eq!(count(&first, SYNC_JOURNAL_PRUNE_ROWS + 2), 1);
    assert!(store.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("first reclaim").is_some());
    assert_eq!(count(&first, SYNC_JOURNAL_PRUNE_ROWS + 2), 1, "first pass respects its row budget");
    db.execute("UPDATE sync_mutations SET published = 1 WHERE vehicle_id = ?1 AND revision = 1", [&first])
        .expect("late publication");

    let clone = store.clone();
    for _ in 0..2 {
        assert!(clone.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("continued reclaim").is_some());
    }
    assert_eq!(count(&first, SYNC_JOURNAL_PRUNE_ROWS + 2), 0, "journal starvation: position beyond protected prefix");
    assert_eq!(count(&second, 1), 0, "later vehicle is reclaimed");
    for _ in 0..2 {
        assert!(store.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("wrapped reclaim").is_some());
    }
    assert_eq!(count(&first, 1), 0, "late publication is reached after wrap-around");
    assert_eq!(count(&first, SYNC_JOURNAL_PRUNE_ROWS + 3), 1, "unpublished row survives");
    let protected: i64 = db.query_row(
        "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1 AND entity IN ('drive', 'charge') AND published = 1",
        [&first], |row| row.get(0),
    ).expect("protected count");
    assert_eq!(protected, SYNC_JOURNAL_PRUNE_ROWS);

    drop(db);
    drop(clone);
    drop(store);
    let reopened = HubStore::open_existing(temporary.path()).expect("reopen");
    assert!(reopened.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("replay reclaim").is_some());
    let remaining: i64 = reopened.open().expect("reopened catalogue").query_row(
        "SELECT count(*) FROM sync_mutations", [], |row| row.get(0),
    ).expect("remaining rows");
    assert_eq!(remaining, SYNC_JOURNAL_PRUNE_ROWS + 1, "replay preserves protected and unpublished rows");
}

#[test]
fn service_reclaim_retries_a_rolled_back_journal_batch() {
    let (_temporary, store) = try_test_store().expect("store");
    let vehicle = Uuid::from_u128(3).to_string();
    let db = store.open().expect("catalogue");
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)",
        [],
    ).expect("source");
    db.execute(
        "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
         VALUES (?1, 'synthetic-source', ?1, 0, 0)",
        [&vehicle],
    ).expect("vehicle");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 1),
                (?1, 2, 'position', 2, 1, 'upsert', '{}', 1),
                (?1, 3, 'drive', 3, 1, 'upsert', '{}', 1),
                (?1, 4, 'position', 4, 1, 'upsert', '{}', 0)",
        [&vehicle],
    ).expect("journal rows");
    db.execute_batch(
        "CREATE TRIGGER abort_journal_batch AFTER DELETE ON sync_mutations
         WHEN OLD.revision = 2
         BEGIN SELECT RAISE(ABORT, 'synthetic journal interruption'); END;",
    ).expect("interruption trigger");

    let error = store.reclaim_storage_if_due_at(true, 1_000, &|| false)
        .expect_err("journal batch must fail");
    assert!(error.to_string().contains("synthetic journal interruption"), "unexpected error: {error:?}");
    let revisions = || -> Vec<i64> {
        db.prepare("SELECT revision FROM sync_mutations WHERE vehicle_id = ?1 ORDER BY revision")
            .expect("revision query")
            .query_map([&vehicle], |row| row.get(0)).expect("revisions")
            .collect::<Result<Vec<_>, _>>().expect("revision rows")
    };
    assert_eq!(revisions(), vec![1, 2, 3, 4], "failed batch is rolled back");
    db.execute_batch("DROP TRIGGER abort_journal_batch").expect("remove interruption");
    assert!(store.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("retry reclaim").is_some());
    assert_eq!(revisions(), vec![3, 4], "retry removes the batch and keeps protected and unpublished rows");
}

#[test]
fn service_reclaim_reaches_later_vehicles_when_the_next_vehicle_is_removed() {
    let (_temporary, store) = try_test_store().expect("store");
    let db = store.open().expect("catalogue");
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)",
        [],
    ).expect("source");
    db.execute(
        "WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 53)
         INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
         SELECT printf('00000000-0000-0000-0000-%012d', n), 'synthetic-source',
                printf('synthetic-%d', n), 0, 0 FROM numbers",
        [],
    ).expect("vehicles");
    let removed = "00000000-0000-0000-0000-000000000051";
    let last = "00000000-0000-0000-0000-000000000053";
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 1)",
        [&last],
    ).expect("later position");

    assert!(store.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("first reclaim").is_some());
    db.execute("DELETE FROM vehicles WHERE vehicle_id = ?1", [&removed]).expect("remove next vehicle");
    assert!(store.reclaim_storage_if_due_at(true, 1_000, &|| false).expect("continued reclaim").is_some());
    let remaining: i64 = db.query_row(
        "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1 AND revision = 1",
        [&last], |row| row.get(0),
    ).expect("later position count");
    assert_eq!(remaining, 0, "the later vehicle is reached within two passes");
}

#[test]
fn journal_prune_revisits_rebound_rows_when_the_saved_range_is_exhausted() {
    let (_temporary, store) = try_test_store().expect("store");
    let mut db = store.open().expect("catalogue");
    let rebound = Uuid::from_u128(1).to_string();
    let other = Uuid::from_u128(2).to_string();
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)", [],
    ).expect("source");
    for vehicle in [&rebound, &other] {
        db.execute(
            "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
             VALUES (?1, 'synthetic-source', ?1, 0, 0)", [vehicle],
        ).expect("vehicle");
    }
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 0),
                (?1, 2, 'position', 2, 1, 'upsert', '{}', 0),
                (?2, 1, 'position', 1, 1, 'upsert', '{}', 1)",
        params![rebound, other],
    ).expect("journal rows");
    let mut cursor = JournalPruneCursor::default();
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        let count = calls.get();
        calls.set(count + 1);
        count > 0
    };
    assert_eq!(prune_published_sync_mutations_from(&mut db, 2, &cancelled, &mut cursor)
        .expect("advance over unpublished rows"), 0);
    assert_eq!(calls.get(), 2, "stop after the rebound car's first batch");

    // A window rebind supersedes the retired lineage's unpublished rows.
    // Here its rebuilt journal is empty, so there is nothing above revision 2.
    db.execute(
        "UPDATE sync_mutations SET published = 1, claimed_until_ms = 0
          WHERE vehicle_id = ?1 AND published = 0", [&rebound],
    ).expect("supersede retired mutations");
    db.execute("DELETE FROM sync_mutations WHERE vehicle_id = ?1 AND revision >= 3", [&rebound])
        .expect("replace reconciliation journal");

    let removed = prune_published_sync_mutations_from(&mut db, 2, &|| false, &mut cursor)
        .expect("reclaim after rebind");
    assert_eq!(removed, 3, "the next reclaim reaches both cars with budget to spare");
    let remaining: i64 = db.query_row("SELECT count(*) FROM sync_mutations", [], |row| row.get(0))
        .expect("remaining rows");
    assert_eq!(remaining, 0, "the rebound rows and the other car's row are reclaimed");
}

#[test]
fn journal_prune_revisits_a_gap_published_after_cancellation() {
    let (_temporary, store) = try_test_store().expect("store");
    let mut db = store.open().expect("catalogue");
    let vehicle = Uuid::from_u128(42).to_string();
    db.execute(
        "INSERT INTO sources(source_id, source_kind, generation, created_at_ms)
         VALUES ('synthetic-source', 'synthetic', 1, 0)",
        [],
    ).expect("source");
    db.execute(
        "INSERT INTO vehicles(vehicle_id, source_id, source_vehicle_key, created_at_ms, last_seen_at_ms)
         VALUES (?1, 'synthetic-source', ?1, 0, 0)",
        [&vehicle],
    ).expect("vehicle");
    db.execute(
        "INSERT INTO sync_mutations
             (vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published)
         VALUES (?1, 1, 'position', 1, 1, 'upsert', '{}', 0),
                (?1, 2, 'position', 2, 1, 'upsert', '{}', 1)",
        [&vehicle],
    ).expect("positions");
    let mut cursor = JournalPruneCursor::default();
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        let count = calls.get();
        calls.set(count + 1);
        count > 0
    };
    let removed = prune_published_sync_mutations_from(&mut db, 1, &cancelled, &mut cursor)
        .expect("cancelled prune");
    assert_eq!(removed, 0, "the unpublished revision uses the entire first batch");
    assert_eq!(calls.get(), 2, "cancellation stops the next batch");
    assert!(!format!("{cursor:?}").contains(&vehicle), "cursor debug must not expose vehicle identifiers");
    db.execute("UPDATE sync_mutations SET published = 1 WHERE vehicle_id = ?1 AND revision = 1", [&vehicle])
        .expect("publish gap");
    for _ in 0..2 {
        prune_published_sync_mutations_from(&mut db, 2_000, &|| false, &mut cursor).expect("resume prune");
    }
    let remaining: i64 = db.query_row(
        "SELECT count(*) FROM sync_mutations WHERE vehicle_id = ?1", [&vehicle], |row| row.get(0),
    ).expect("remaining positions");
    assert_eq!(remaining, 0, "the newly published gap is reached after wrap-around");
}

/// The content-addressed pack objects under `packs/sha256`, by file name, with
/// the SHA-256 of their bytes.
pub(super) fn pack_object_hashes(store: &HubStore) -> BTreeMap<String, String> {
    let mut hashes = BTreeMap::new();
    for entry in std::fs::read_dir(store.packs_dir().join("sha256")).expect("pack objects") {
        let entry = entry.expect("pack object entry");
        if entry.file_type().expect("pack object type").is_file() {
            let bytes = std::fs::read(entry.path()).expect("pack object bytes");
            hashes.insert(
                entry.file_name().to_string_lossy().into_owned(),
                hex::encode(Sha256::digest(&bytes)),
            );
        }
    }
    hashes
}

fn head_candidate(
    temporary: &std::path::Path,
    store: &HubStore,
    name: &str,
    chunks: u32,
    head_sequence: u64,
) -> (
    ProjectionBinding,
    crate::sync::physical_fragments::StagedPhysicalProjectionV3,
) {
    crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source_and_sequence(
        &temporary.join(name),
        store,
        &CursorKey::from_bytes([29; 32]),
        chunks,
        SOURCE,
        head_sequence,
    )
}

fn chunk_files(
    store: &HubStore,
    admission: &PendingPhysicalV3Admission,
) -> Vec<(std::path::PathBuf, u64)> {
    admission
        .manifest
        .chunks
        .iter()
        .map(|chunk| {
            (
                store
                    .packs_dir()
                    .join("sha256")
                    .join(format!("{}.sqlite.zst", chunk.sha256)),
                chunk.compressed_bytes,
            )
        })
        .collect()
}

fn write_unreferenced_pack(store: &HubStore, fill: u8, bytes: usize) -> String {
    let digest = hex::encode([fill; 32]);
    std::fs::write(
        store
            .packs_dir()
            .join("sha256")
            .join(format!("{digest}.sqlite.zst")),
        vec![fill; bytes],
    )
    .expect("unreferenced pack");
    digest
}

fn retained_receipts(store: &HubStore) -> Vec<String> {
    store
        .open()
        .expect("catalogue")
        .prepare("SELECT receipt_id FROM retained_physical_v3_admissions ORDER BY head_sequence")
        .expect("retained query")
        .query_map([], |row| row.get(0))
        .expect("retained rows")
        .collect::<Result<_, _>>()
        .expect("retained receipts")
}

/// Three public heads: the first expired past its delete grace, the second
/// inside its retention, the third current; the vehicle's kept import stage
/// and source sessions; one orphan pack, one orphan pack a live backup pins,
/// and one stage copy an interrupted hand-back left.
struct PublicFixture {
    _temporary: tempfile::TempDir,
    store: HubStore,
    expired: PendingPhysicalV3Admission,
    retained: PendingPhysicalV3Admission,
    current: PendingPhysicalV3Admission,
    orphan_bytes: u64,
    pinned_bytes: u64,
    kept_paths: Vec<std::path::PathBuf>,
    stray_copy: std::path::PathBuf,
    now_ms: i64,
}

const KEPT_STAGE_BYTES: u64 = 500;
const KEPT_SOURCE_BYTES: u64 = 50;
const STRAY_COPY_BYTES: u64 = 900;

/// The kept stage and source sessions of `vehicle_id`, a stray stage copy,
/// and one file of another shape that the census does not count.
fn write_kept_stages(
    store: &HubStore,
    vehicle_id: Uuid,
) -> (Vec<std::path::PathBuf>, std::path::PathBuf) {
    let kept = store.packs_dir().join("physical-kept");
    let staging = kept.join(".staging");
    std::fs::create_dir_all(&staging).expect("kept stages");
    let stage = staging.join(format!("{vehicle_id}.sqlite"));
    let source = kept.join(format!("{vehicle_id}.source.json"));
    let stray = staging.join(format!("{}.sqlite", Uuid::from_u128(0x2929)));
    std::fs::write(&stage, vec![1; KEPT_STAGE_BYTES as usize]).expect("kept stage");
    std::fs::write(&source, vec![2; KEPT_SOURCE_BYTES as usize]).expect("kept source");
    std::fs::write(&stray, vec![3; STRAY_COPY_BYTES as usize]).expect("stray copy");
    std::fs::write(staging.join("other-shape.txt"), b"not counted").expect("other file");
    // The legacy record that names the pair.
    let digest = "ab".repeat(32);
    let gate = store.try_acquire_publication_gate().expect("gate");
    store
        .record_physical_v3_kept(
            &gate,
            vehicle_id,
            Some(&PhysicalV3Kept { stage: digest.clone(), source: digest, archive: None }),
        )
        .expect("kept record");
    (vec![stage, source], stray)
}

fn public_fixture() -> PublicFixture {
    let (temporary, store) = try_test_store().expect("store");
    let first_retained_at = 1_000;
    let second_retained_at = first_retained_at + RETENTION + GRACE + 10;
    let now_ms = second_retained_at + 10;
    let (binding, first) = head_candidate(temporary.path(), &store, "first", 2, 1);
    let gate = store.try_acquire_publication_gate().expect("gate");
    let expired = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("first head");
    let (second_binding, second) = head_candidate(temporary.path(), &store, "second", 3, 2);
    assert_eq!(second_binding, binding);
    let retained = store
        .rotate_and_activate_physical_v3_admission_with_delta_at(
            &gate,
            second,
            None,
            first_retained_at,
        )
        .expect("second head");
    let (_, third) = head_candidate(temporary.path(), &store, "third", 4, 3);
    let current = store
        .rotate_and_activate_physical_v3_admission_with_delta_at(
            &gate,
            third,
            None,
            second_retained_at,
        )
        .expect("third head");
    drop(gate);
    let (kept_paths, stray_copy) = write_kept_stages(&store, binding.vehicle_id);
    write_unreferenced_pack(&store, 0x0a, 700);
    let pinned = write_unreferenced_pack(&store, 0x0b, 300);
    store
        .open()
        .expect("catalogue")
        .execute(
            "INSERT INTO backup_pack_pins (pin_id, sha256, expires_at_ms) VALUES (?1, ?2, ?3)",
            params![Uuid::from_u128(29).to_string(), pinned, now_ms + 60_000],
        )
        .expect("backup pin");
    PublicFixture {
        _temporary: temporary,
        store,
        expired,
        retained,
        current,
        orphan_bytes: 700,
        pinned_bytes: 300,
        kept_paths,
        stray_copy,
        now_ms,
    }
}

fn bytes_of(files: &[(std::path::PathBuf, u64)]) -> u64 {
    files.iter().map(|(_, bytes)| bytes).sum()
}

#[test]
fn storage_census_counts_each_class_and_only_unneeded_bytes_as_reclaimable() {
    let fixture = public_fixture();
    let store = &fixture.store;
    let current = chunk_files(store, &fixture.current);
    let retained = chunk_files(store, &fixture.retained);
    let expired = chunk_files(store, &fixture.expired);
    let hashes_before = pack_object_hashes(store);

    let census = store.storage_census_at(fixture.now_ms).expect("census");

    assert_eq!(
        census.current_heads,
        StorageCensusClass {
            files: 4,
            bytes: bytes_of(&current),
            reclaimable_files: 0,
            reclaimable_bytes: 0,
        }
    );
    assert_eq!(
        census.retained_prior_heads,
        StorageCensusClass {
            files: 5,
            bytes: bytes_of(&retained) + bytes_of(&expired),
            reclaimable_files: 2,
            reclaimable_bytes: bytes_of(&expired),
        }
    );
    assert_eq!(
        census.import_bases,
        StorageCensusClass {
            files: 2,
            bytes: KEPT_STAGE_BYTES + KEPT_SOURCE_BYTES,
            reclaimable_files: 0,
            reclaimable_bytes: 0,
        }
    );
    assert_eq!(
        census.orphans,
        StorageCensusClass {
            files: 3,
            bytes: fixture.orphan_bytes + fixture.pinned_bytes + STRAY_COPY_BYTES,
            reclaimable_files: 2,
            reclaimable_bytes: fixture.orphan_bytes + STRAY_COPY_BYTES,
        }
    );
    assert_eq!(census.deltas, StorageCensusClass::default());
    assert_eq!(census.prepared_maps, StorageCensusClass::default());
    assert_eq!(census.total.files, 14);
    assert_eq!(
        census.total.reclaimable_bytes,
        bytes_of(&expired) + fixture.orphan_bytes + STRAY_COPY_BYTES
    );
    // Inside the delete grace an expired head is still needed: a download
    // that began before expiry may still be reading it.
    let inside_grace = store
        .storage_census_at(1_000 + RETENTION + GRACE - 1)
        .expect("census inside the grace");
    assert_eq!(inside_grace.retained_prior_heads.reclaimable_files, 0);

    // Counts and sizes only: no digest, path or identifier in the output.
    let printed = serde_json::to_string(&census).expect("census JSON");
    assert!(!printed.contains('/'));
    for name in hashes_before.keys() {
        assert!(!printed.contains(name.trim_end_matches(".sqlite.zst")));
    }
    assert!(!printed.contains(&fixture.current.vehicle_id.to_string()));
    // Read-only: nothing is removed or rewritten.
    assert_eq!(pack_object_hashes(store), hashes_before);
    assert_eq!(retained_receipts(store).len(), 2);
}

#[test]
fn storage_reclaim_removes_exactly_the_census_bytes_and_keeps_every_needed_pack() {
    let fixture = public_fixture();
    let store = &fixture.store;
    let expired = chunk_files(store, &fixture.expired);
    let census = store.storage_census_at(fixture.now_ms).expect("census");
    let mut kept = pack_object_hashes(store);
    for (path, _) in &expired {
        kept.remove(path.file_name().unwrap().to_str().unwrap());
    }
    kept.remove(&format!("{}.sqlite.zst", hex::encode([0x0a; 32])));
    let kept_stage_bytes = fixture
        .kept_paths
        .iter()
        .map(|path| std::fs::read(path).expect("kept file"))
        .collect::<Vec<_>>();

    let report = store.reclaim_storage_at(fixture.now_ms).expect("reclaim");

    assert_eq!(report.before, census);
    assert_eq!(report.reclaimed_files, census.total.reclaimable_files);
    assert_eq!(report.reclaimed_bytes, census.total.reclaimable_bytes);
    assert_eq!(report.after.total.reclaimable_bytes, 0);
    assert_eq!(report.after.total.bytes, census.total.bytes - report.reclaimed_bytes);
    // Every kept pack is byte for byte what it was.
    assert_eq!(pack_object_hashes(store), kept);
    assert_eq!(
        fixture
            .kept_paths
            .iter()
            .map(|path| std::fs::read(path).expect("kept file after reclaim"))
            .collect::<Vec<_>>(),
        kept_stage_bytes
    );
    assert!(!fixture.stray_copy.exists());
    assert!(
        store
            .packs_dir()
            .join("physical-kept/.staging/other-shape.txt")
            .is_file()
    );
    assert_eq!(retained_receipts(store), vec![fixture.retained.receipt_id.clone()]);
    assert_eq!(
        store
            .pending_physical_v3_admission_for_vehicle(fixture.current.vehicle_id)
            .expect("current head after reclaim"),
        Some(fixture.current.clone())
    );
    assert!(
        store
            .retained_physical_v3_admission_for_receipt_at(
                fixture.current.vehicle_id,
                &fixture.retained.receipt_id,
                fixture.now_ms,
                true,
            )
            .expect("retained head after reclaim")
            .is_some()
    );
    // A second run finds nothing left.
    let again = store.reclaim_storage_at(fixture.now_ms).expect("second reclaim");
    assert_eq!((again.reclaimed_files, again.reclaimed_bytes), (0, 0));
    assert_eq!(again.after, report.after);
}

#[test]
fn storage_reclaim_resumes_after_an_interrupted_run() {
    let fixture = public_fixture();
    let store = &fixture.store;
    let expired = chunk_files(store, &fixture.expired);
    let census = store.storage_census_at(fixture.now_ms).expect("census");
    // A run that stopped after its first removal, before the rows went.
    std::fs::remove_file(&expired[0].0).expect("first removal");
    let partial = store.storage_census_at(fixture.now_ms).expect("partial census");
    assert_eq!(
        partial.total.reclaimable_bytes,
        census.total.reclaimable_bytes - expired[0].1
    );
    assert_eq!(retained_receipts(store).len(), 2);

    let report = store.reclaim_storage_at(fixture.now_ms).expect("resumed reclaim");

    assert_eq!(report.reclaimed_files, census.total.reclaimable_files - 1);
    assert_eq!(
        report.reclaimed_bytes,
        census.total.reclaimable_bytes - expired[0].1
    );
    assert_eq!(report.after.total.reclaimable_files, 0);
    assert_eq!(retained_receipts(store), vec![fixture.retained.receipt_id.clone()]);
    assert!(expired.iter().all(|(path, _)| !path.exists()));
}

/// A service that stops does not wait for a long reclaim: it ends between two
/// files, keeps the rows that name the rest, and the next run finishes.
#[test]
fn storage_reclaim_stops_between_two_files_when_the_service_stops() {
    let fixture = public_fixture();
    let store = &fixture.store;
    let census = store.storage_census_at(fixture.now_ms).expect("census");
    assert!(census.total.reclaimable_files > 1);
    let asked = std::cell::Cell::new(0);
    let stopping = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };

    let stopped = store.reclaim_storage_if_due_at(false, fixture.now_ms, &stopping).expect("stopped reclaim");

    assert_eq!(stopped, None);
    let left = store.storage_census_at(fixture.now_ms).expect("partial census");
    assert_eq!(left.total.reclaimable_files, census.total.reclaimable_files - 1);
    assert_eq!(retained_receipts(store).len(), 2);
    let report = store
        .reclaim_storage_if_due_at(false, fixture.now_ms, &|| false)
        .expect("next reclaim")
        .expect("still due");
    assert_eq!(report.reclaimed_files, census.total.reclaimable_files - 1);
    assert_eq!(report.after.total.reclaimable_files, 0);
    assert_eq!(retained_receipts(store), vec![fixture.retained.receipt_id.clone()]);
}

#[test]
fn storage_reclaim_keeps_a_blocked_rotations_predecessor_for_its_recovery() {
    let (temporary, store) = try_test_store().expect("store");
    let (_, first) = head_candidate(temporary.path(), &store, "first", 2, 1);
    let gate = store.try_acquire_publication_gate().expect("gate");
    let predecessor = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("first head");
    let (_, second) = head_candidate(temporary.path(), &store, "second", 3, 2);
    let blocked = store
        .rotate_pending_physical_v3_admission_at(&gate, second, 1_000)
        .expect("blocked rotation");
    drop(gate);
    // The last moment of the predecessor's 24-hour retention.
    let now_ms = 1_000 + RETENTION - 1;
    let hashes = pack_object_hashes(&store);
    let census = store.storage_census_at(now_ms).expect("census");
    assert_eq!(census.current_heads.files, 3);
    assert_eq!(census.retained_prior_heads.files, 2);
    assert_eq!(census.total.reclaimable_files, 0);

    let report = store.reclaim_storage_at(now_ms).expect("reclaim");

    assert_eq!((report.reclaimed_files, report.reclaimed_bytes), (0, 0));
    assert_eq!(pack_object_hashes(&store), hashes);
    assert_eq!(retained_receipts(&store), vec![predecessor.receipt_id.clone()]);
    match store
        .physical_v3_publication_state_for_vehicle_at(blocked.vehicle_id, now_ms)
        .expect("recovery state after reclaim")
    {
        PhysicalV3PublicationState::Blocked { current, retained } => {
            assert_eq!(current, blocked);
            assert_eq!(retained.admission, predecessor);
        }
        _ => panic!("the blocked rotation is no longer recoverable"),
    }
}

/// Each head is a complete new set of head-bound packs. A public rotation and the
/// running service's reclaim together keep the folder at the heads still inside
/// their retention and grace, however many were published, and never touch those.
/// Which of the two frees a small expired head first does not matter.
#[test]
fn storage_reclaim_in_the_service_bounds_the_folder_over_many_heads() {
    const HEADS: u64 = 8;
    const CHUNKS: u32 = 2;
    let interval = RETENTION / 2;
    let (temporary, store) = try_test_store().expect("store");
    // Each head with the time its successor replaced it.
    let mut heads: Vec<(PendingPhysicalV3Admission, Option<i64>)> = Vec::new();
    for sequence in 1..=HEADS {
        let now_ms = 1_000 + i64::try_from(sequence).expect("sequence") * interval;
        let (_, candidate) =
            head_candidate(temporary.path(), &store, &format!("head-{sequence}"), CHUNKS, sequence);
        let gate = store.try_acquire_publication_gate().expect("gate");
        let admission = if sequence == 1 {
            store.stage_pending_physical_v3_admission(&gate, candidate)
        } else {
            store.rotate_and_activate_physical_v3_admission_with_delta_at(&gate, candidate, None, now_ms)
        }
        .expect("published head");
        drop(gate);
        if let Some((_, replaced_at_ms)) = heads.last_mut() {
            *replaced_at_ms = Some(now_ms);
        }
        heads.push((admission, None));

        if let Some(report) = store.reclaim_storage_if_due_at(false, now_ms, &|| false).expect("service reclaim") {
            assert!(report.reclaimed_bytes > 0, "head {sequence}: a due reclaim frees its head");
        }

        let mut kept = 0;
        for (head, replaced_at_ms) in &heads {
            let needed = replaced_at_ms.is_none_or(|at| at + RETENTION + GRACE > now_ms);
            kept += usize::from(needed);
            for (path, _) in chunk_files(&store, head) {
                assert_eq!(path.is_file(), needed, "head {} at {sequence}", head.head_sequence);
            }
        }
        // The current head and the three replaced within 25 hours at most.
        assert!(kept <= 4, "head {sequence}: {kept} heads kept");
        assert_eq!(pack_object_hashes(&store).len(), kept * CHUNKS as usize);
    }
    let gone = heads.iter().filter(|(head, _)| chunk_files(&store, head).iter().all(|(path, _)| !path.is_file())).count();
    assert_eq!(gone, HEADS as usize - 4, "every head past its retention and grace is gone");
}

#[test]
fn storage_reclaim_in_the_service_runs_only_when_due_and_waits_for_the_gate() {
    let fixture = public_fixture();
    let store = &fixture.store;
    let expired = chunk_files(store, &fixture.expired);
    let hashes = pack_object_hashes(store);
    // One moment before the first head's grace ends nothing is due, although
    // the store holds an orphan the periodic sweep would remove.
    let grace_ends_ms = 1_000 + RETENTION + GRACE;
    assert_eq!(store.reclaim_storage_if_due_at(false, grace_ends_ms - 1, &|| false).expect("not due"), None);
    assert_eq!(pack_object_hashes(store), hashes);

    // Due, but a publication holds the gate: nothing runs and nothing fails.
    let gate = store.try_acquire_publication_gate().expect("gate");
    for sweep in [false, true] {
        assert_eq!(store.reclaim_storage_if_due_at(sweep, fixture.now_ms, &|| false).expect("gate held"), None);
    }
    assert_eq!(pack_object_hashes(store), hashes);
    assert_eq!(retained_receipts(store).len(), 2);
    drop(gate);

    let report = store
        .reclaim_storage_if_due_at(false, fixture.now_ms, &|| false)
        .expect("due reclaim")
        .expect("the expired head is due");
    assert_eq!(report.before.total.reclaimable_bytes, report.reclaimed_bytes);
    assert!(expired.iter().all(|(path, _)| !path.exists()));
    // The live backup's pinned pack and the retained head stay.
    let pinned = format!("{}.sqlite.zst", hex::encode([0x0b; 32]));
    assert!(pack_object_hashes(store).contains_key(&pinned));
    assert!(chunk_files(store, &fixture.retained).iter().all(|(path, _)| path.is_file()));

    // Its rows went with it, so it is not due again; the sweep still runs.
    assert_eq!(store.reclaim_storage_if_due_at(false, fixture.now_ms, &|| false).expect("nothing due"), None);
    write_unreferenced_pack(store, 0x0c, 400);
    let swept = store
        .reclaim_storage_if_due_at(true, fixture.now_ms, &|| false)
        .expect("sweep")
        .expect("the sweep runs");
    assert_eq!((swept.reclaimed_files, swept.reclaimed_bytes), (1, 400));
}

/// Lab run: the census of a store copy named by `TESATLAS_HUB_CENSUS_STORE`,
/// opened read-only and printed as counts and sizes only.
#[test]
#[ignore = "lab: needs a store copy"]
fn storage_census_of_a_lab_store_copy() {
    let data_dir = std::env::var_os("TESATLAS_HUB_CENSUS_STORE")
        .filter(|path| !path.is_empty())
        .expect("set TESATLAS_HUB_CENSUS_STORE to a private lab copy");
    let store = HubStore::open_read_only(&data_dir).expect("store copy");
    let census = store.storage_census().expect("census");
    println!("{}", serde_json::to_string(&census).expect("census JSON"));
    // With TESATLAS_HUB_CENSUS_RECLAIM set, the copy is then reclaimed and
    // the receipt printed.
    if std::env::var_os("TESATLAS_HUB_CENSUS_RECLAIM").is_some() {
        drop(store);
        let store = HubStore::initialize(&data_dir).expect("writable store copy");
        let report = store.reclaim_storage().expect("reclaim");
        println!("{}", serde_json::to_string(&report).expect("reclaim JSON"));
    }
}

#[test]
fn storage_census_and_reclaim_refuse_a_linked_pack_directory_and_leave_outside_files() {
    for linked in ["sha256", "physical-kept", "physical-kept/.staging"] {
        let fixture = public_fixture();
        let store = &fixture.store;
        let outside = tempfile::tempdir().expect("outside directory");
        let stray = Uuid::from_u128(0x2930);
        let outside_files = [
            outside.path().join(format!("{}.sqlite.zst", "ab".repeat(32))),
            outside.path().join(format!("{stray}.sqlite")),
            outside.path().join(format!("{stray}.source.json")),
        ];
        for path in &outside_files {
            std::fs::write(path, b"outside the store").expect("outside file");
        }
        let link = store.packs_dir().join(linked);
        if std::fs::symlink_metadata(&link).is_ok() {
            std::fs::rename(&link, link.with_extension("moved")).expect("move aside");
        }
        std::os::unix::fs::symlink(outside.path(), &link).expect("directory link");

        assert!(store.storage_census_at(fixture.now_ms).is_err(), "{linked}");
        assert!(store.reclaim_storage_at(fixture.now_ms).is_err(), "{linked}");
        assert!(outside_files.iter().all(|path| path.exists()), "{linked}");
    }
}

const BASE_BYTES: usize = 1 << 20;

fn kept_record(archive: Option<(Uuid, u64)>) -> PhysicalV3Kept {
    let digest = "cd".repeat(32);
    PhysicalV3Kept {
        stage: digest.clone(),
        source: digest.clone(),
        archive: archive.map(|(generation, bytes)| PhysicalV3KeptArchive {
            generation,
            format: 1,
            digest,
            bytes,
            decoded_bytes: bytes * 10,
        }),
    }
}

fn put_kept_record(store: &HubStore, vehicle_id: Uuid, record: &PhysicalV3Kept) {
    let gate = store.try_acquire_publication_gate().expect("gate");
    store
        .record_physical_v3_kept(&gate, vehicle_id, Some(record))
        .expect("kept record");
}

fn kept_dir(store: &HubStore) -> std::path::PathBuf {
    let kept = store.packs_dir().join("physical-kept");
    std::fs::create_dir_all(kept.join(".staging")).expect("kept directory");
    kept
}

fn kept_write(path: &std::path::Path, bytes: usize) {
    std::fs::write(path, vec![7; bytes]).expect("kept file");
}

#[test]
fn storage_reclaim_decides_kept_ownership_from_references_not_vehicles() {
    let (_temporary, store) = try_test_store().expect("store");
    let kept = kept_dir(&store);
    let (live, orphan, unreferenced) =
        (Uuid::from_u128(0x71), Uuid::from_u128(0x72), Uuid::from_u128(0x73));
    let (generation, old_generation) = (Uuid::from_u128(0x81), Uuid::from_u128(0x82));
    // `unreferenced` has no kept record whatever the vehicles table says.
    let (record, named) = compact_replay_base(&store, live, generation);
    put_kept_record(&store, live, &record);
    let freed = [
        kept.join(format!("{live}.{old_generation}.kept")),
        kept.join(format!("{live}.{old_generation}.source.json")),
        kept.join(format!("{live}.{old_generation}.kept.partial")),
        kept.join(format!("{live}.{old_generation}.source.{}.tmp", Uuid::from_u128(0x90))),
        kept.join(format!("{orphan}.{generation}.kept")),
        kept.join(format!("{unreferenced}.source.json")),
        kept.join(".staging").join(format!("{orphan}.sqlite")),
        kept.join(".staging").join(format!("{unreferenced}.sqlite")),
        // A stale legacy stage beside an archive record.
        kept.join(".staging").join(format!("{live}.sqlite")),
    ];
    for path in &freed {
        kept_write(path, BASE_BYTES / 4);
    }
    let freed_bytes = (BASE_BYTES / 4 * freed.len()) as u64;
    let named_bytes: u64 = named.iter().map(|file| std::fs::metadata(file).unwrap().len()).sum();

    let census = store.storage_census_at(1_000).expect("census");
    assert_eq!(census.import_bases.files, 2);
    assert_eq!(census.import_bases.bytes, named_bytes);
    assert_eq!(census.orphans.files, freed.len() as u64);
    assert_eq!(census.orphans.reclaimable_bytes, freed_bytes);
    assert_eq!(census.refused, StorageCensusClass::default());

    let report = store.reclaim_storage_at(1_000).expect("reclaim");
    assert_eq!(report.reclaimed_files, freed.len() as u64);
    assert_eq!(report.reclaimed_bytes, freed_bytes);
    assert_eq!(report.after.total.bytes, named_bytes);
    assert!(freed.iter().all(|path| !path.exists()));
    assert!(named.iter().all(|path| path.is_file()));
    let again = store.reclaim_storage_at(1_000).expect("second reclaim");
    assert_eq!((again.reclaimed_files, again.reclaimed_bytes), (0, 0));
    assert_eq!(again.after, report.after);
}

#[test]
fn storage_reclaim_frees_exactly_the_orphans_bytes_of_two_equal_bases() {
    let (_temporary, store) = try_test_store().expect("store");
    let kept = kept_dir(&store);
    let (live, orphan) = (Uuid::from_u128(0x71), Uuid::from_u128(0x72));
    put_kept_record(&store, live, &kept_record(None));
    kept_write(&kept.join(".staging").join(format!("{live}.sqlite")), BASE_BYTES);
    kept_write(&kept.join(".staging").join(format!("{orphan}.sqlite")), BASE_BYTES);
    let before = store.storage_census_at(1_000).expect("census").total.bytes;
    let report = store.reclaim_storage_at(1_000).expect("reclaim");
    assert_eq!(report.reclaimed_bytes, BASE_BYTES as u64);
    assert_eq!(report.after.total.bytes, before - BASE_BYTES as u64);
    assert!(kept.join(".staging").join(format!("{live}.sqlite")).is_file());
}

#[test]
fn storage_reclaim_refuses_links_damaged_records_and_a_wrong_sized_archive() {
    let (_temporary, store) = try_test_store().expect("store");
    let kept = kept_dir(&store);
    let outside = tempfile::tempdir().expect("outside");
    let target = outside.path().join("target");
    kept_write(&target, 64);
    let (good, damaged, hard) =
        (Uuid::from_u128(0x71), Uuid::from_u128(0x72), Uuid::from_u128(0x73));
    let generation = Uuid::from_u128(0x81);
    // A wrong-sized archive of a valid record, a damaged record's files, a
    // symlink and a hard link of an unowned name.
    put_kept_record(&store, good, &kept_record(Some((generation, 5))));
    let archive = kept.join(format!("{good}.{generation}.kept"));
    kept_write(&archive, 99);
    store
        .open()
        .expect("catalogue")
        .execute(
            "INSERT INTO hub_metadata(key, value) VALUES (?1, 'not json')",
            params![format!("physical_v3_kept:{damaged}")],
        )
        .expect("damaged record");
    let damaged_file = kept.join(format!("{damaged}.source.json"));
    kept_write(&damaged_file, 40);
    let symlink = kept.join(".staging").join(format!("{}.sqlite", Uuid::from_u128(0x74)));
    std::os::unix::fs::symlink(&target, &symlink).expect("symlink");
    let first = kept.join(format!("{hard}.source.json"));
    kept_write(&first, 30);
    let second = outside.path().join("second-name");
    std::fs::hard_link(&first, &second).expect("hard link");

    let census = store.storage_census_at(1_000).expect("census");
    assert_eq!(census.refused.files, 4);
    assert_eq!(census.total.reclaimable_bytes, 0);
    let report = store.reclaim_storage_at(1_000).expect("reclaim");
    assert_eq!((report.reclaimed_files, report.reclaimed_bytes), (0, 0));
    for path in [&archive, &damaged_file, &first, &second, &target] {
        assert!(path.is_file(), "{path:?}");
    }
    assert!(std::fs::symlink_metadata(&symlink).is_ok());
}

#[test]
fn storage_reclaim_keeps_replay_base_on_catalogue_query_error() {
    let (_temporary, store) = try_test_store().expect("store");
    let kept = kept_dir(&store);
    let vehicle = Uuid::from_u128(0x71);
    let generation = Uuid::from_u128(0x81);
    let archive = kept.join(format!("{vehicle}.{generation}.kept"));
    let source = kept.join(format!("{vehicle}.{generation}.source.json"));
    let archive_bytes = b"synthetic archive";
    let source_bytes = br#"{"synthetic":true}"#;
    std::fs::write(&archive, archive_bytes).expect("write archive");
    std::fs::write(&source, source_bytes).expect("write source");
    put_kept_record(&store, vehicle, &kept_record(Some((generation, archive_bytes.len() as u64))));
    assert_eq!(store.storage_census_at(1_000).expect("healthy census").import_bases.files, 2);

    // SQLite accepts these bytes as TEXT, but the kept-record query cannot decode them.
    let updated = store
        .open()
        .expect("catalogue")
        .execute(
            "UPDATE hub_metadata SET value = CAST(X'80' AS TEXT) WHERE key = ?1",
            params![format!("physical_v3_kept:{vehicle}")],
        )
        .expect("damage kept record");
    assert_eq!(updated, 1);

    let error = store.reclaim_storage_at(1_000).expect_err("reclaim must return the query error");
    assert!(
        matches!(&error, StoreError::Query(rusqlite::Error::Utf8Error(1, _))),
        "unexpected reclaim error: {error:?}"
    );
    assert_eq!(std::fs::read(&archive).expect("retained archive").as_slice(), archive_bytes);
    assert_eq!(std::fs::read(&source).expect("retained source").as_slice(), source_bytes);
}

#[test]
fn storage_reclaim_holds_every_kept_file_when_a_record_names_no_vehicle() {
    let (_temporary, store) = try_test_store().expect("store");
    let kept = kept_dir(&store);
    let stray = kept.join(".staging").join(format!("{}.sqlite", Uuid::from_u128(0x72)));
    kept_write(&stray, 500);
    store
        .open()
        .expect("catalogue")
        .execute(
            "INSERT INTO hub_metadata(key, value) VALUES ('physical_v3_kept:not-a-vehicle', '{}')",
            [],
        )
        .expect("unknown record");
    let report = store.reclaim_storage_at(1_000).expect("reclaim");
    assert_eq!(report.reclaimed_bytes, 0);
    assert_eq!(report.after.refused.files, 1);
    assert!(stray.is_file());
}

#[test]
fn storage_reclaim_refuses_a_differently_cased_conflicting_kept_key() {
    for (case, archive) in [("archive", true), ("legacy", false)] {
        let (_temporary, store) = try_test_store().expect("store");
        let kept = kept_dir(&store);
        let live = Uuid::from_u128(0xabcdefab_cdef_4abc_8def_abcdefabcdef);
        let generation = Uuid::from_u128(1);
        let rival = Uuid::from_u128(2);
        let live_record = kept_record(archive.then_some((generation, BASE_BYTES as u64)));
        put_kept_record(&store, live, &live_record);
        let paths: Vec<_> = if archive {
            vec![
                kept.join(format!("{live}.{generation}.kept")),
                kept.join(format!("{live}.{generation}.source.json")),
            ]
        } else {
            vec![
                kept.join(format!("{live}.source.json")),
                kept.join(".staging").join(format!("{live}.sqlite")),
            ]
        };
        for path in &paths {
            kept_write(path, BASE_BYTES);
        }
        let alias = kept_record(Some((rival, BASE_BYTES as u64)));
        store
            .open()
            .expect("catalogue")
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)",
                [
                    format!("physical_v3_kept:{}", live.to_string().to_uppercase()),
                    serde_json::to_string(&alias).expect("record"),
                ],
            )
            .expect("alias record");
        let report = store.reclaim_storage_at(1_000).expect("reclaim");
        assert_eq!(report.reclaimed_bytes, 0, "{case}");
        assert!(report.after.refused.files >= 1, "{case}");
        for path in &paths {
            assert!(path.is_file(), "{case}: {}", path.display());
        }
    }
}

fn compact_replay_base(
    store: &HubStore,
    vehicle: Uuid,
    generation: Uuid,
) -> (PhysicalV3Kept, [std::path::PathBuf; 2]) {
    use crate::source_db_stage::{KeptArchiveExpected, KeptArchiveIdentity, SourceDbStage};
    use std::os::unix::fs::PermissionsExt;

    let kept = kept_dir(store);
    for directory in [&kept, &kept.join(".staging")] {
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut stage = SourceDbStage::create_physical_v3(
        store.imports_dir(),
        crate::sync::physical_fragments::tests::stage_limits(),
    )
    .unwrap();
    crate::sync::physical_fragments::tests::seed_roots(&mut stage);
    stage.seal().unwrap();
    let binding = replay_binding(store, vehicle);
    let mut hash = Sha256::new();
    hash.update(b"hub kept archive binding v1\n");
    hash.update(binding.installation_id.as_bytes());
    hash.update(binding.account_id.as_bytes());
    hash.update(binding.vehicle_id.as_bytes());
    hash.update(binding.generation.to_be_bytes());
    hash.update(binding.selected_car_id.to_be_bytes());
    let identity = KeptArchiveIdentity { vehicle_id: vehicle, binding: hash.finalize().into() };
    let archive_name = format!("{vehicle}.{generation}.kept");
    let archive = stage.write_kept_archive(&kept, &archive_name, identity).unwrap();
    stage.discard().unwrap();
    let source = kept.join(format!("{vehicle}.{generation}.source.json"));
    let source_bytes = replay_source(&binding);
    std::fs::write(&source, &source_bytes).unwrap();
    let logical = archive.logical.to_string();
    let digest = archive.digest.to_string();
    SourceDbStage::decode_kept_archive(
        &kept,
        &archive_name,
        KeptArchiveExpected {
            identity,
            logical: &logical,
            digest: &digest,
            bytes: archive.bytes,
            decoded_bytes: archive.decoded_bytes,
        },
    )
    .expect("the matching compact replay base can be opened")
    .discard()
    .unwrap();
    let record = PhysicalV3Kept {
        stage: logical,
        source: Sha256Digest::of_bytes(&source_bytes).to_string(),
        archive: Some(PhysicalV3KeptArchive {
            generation,
            format: archive.format,
            digest,
            bytes: archive.bytes,
            decoded_bytes: archive.decoded_bytes,
        }),
    };
    (record, [kept.join(archive_name), source])
}

fn replay_binding(store: &HubStore, vehicle: Uuid) -> ProjectionBinding {
    ProjectionBinding {
        installation_id: store.installation_id().unwrap(),
        account_id: Uuid::from_u128(0x46),
        vehicle_id: vehicle,
        generation: 1,
        selected_car_id: 1,
    }
}

fn replay_source(binding: &ProjectionBinding) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"binding": binding, "drives": [], "charges": []})).unwrap()
}

#[test]
fn storage_reclaim_holds_replay_generations_until_the_current_pair_is_valid() {
    let (_temporary, store) = try_test_store().unwrap();
    let vehicle = Uuid::from_u128(0x71);
    let (_, retained) = compact_replay_base(&store, vehicle, Uuid::from_u128(0x80));
    let retained_bytes = retained.each_ref().map(|path| std::fs::read(path).unwrap());
    let (record, current) = compact_replay_base(&store, vehicle, Uuid::from_u128(0x81));
    let current_bytes = current.each_ref().map(|path| std::fs::read(path).unwrap());
    put_kept_record(&store, vehicle, &record);
    let assert_held = |case| {
        let report = store.reclaim_storage_at(1_000).unwrap();
        assert_eq!(report.reclaimed_files, 0, "{case}");
        assert!(report.after.refused.files >= 2, "{case}");
        for (path, bytes) in retained.iter().zip(&retained_bytes) {
            assert_eq!(&std::fs::read(path).unwrap(), bytes, "{case}");
        }
    };

    for path in &current {
        std::fs::remove_file(path).unwrap();
    }
    assert_held("recorded generation is missing");
    std::fs::write(&current[0], &current_bytes[0]).unwrap();
    assert_held("recorded source is missing");

    let mut wrong_source = current_bytes[1].clone();
    wrong_source[0] ^= 1;
    std::fs::write(&current[1], &wrong_source).unwrap();
    assert_held("same-size source does not match the catalogue");
    std::fs::write(&current[1], &current_bytes[1]).unwrap();
    std::fs::write(&current[0], &current_bytes[0][..current_bytes[0].len() - 1]).unwrap();
    assert_held("current archive has the wrong size");
    let mut wrong_archive = current_bytes[0].clone();
    *wrong_archive.last_mut().unwrap() ^= 1;
    std::fs::write(&current[0], &wrong_archive).unwrap();
    assert_held("same-size archive does not match the catalogue");
    std::fs::write(&current[0], &current_bytes[0]).unwrap();

    let mut unknown_archive = serde_json::to_value(&record).unwrap();
    let fields = unknown_archive.as_object_mut().unwrap();
    let archive = fields.remove("archive").unwrap();
    fields.insert("archive_v2".into(), archive);
    store
        .open()
        .unwrap()
        .execute(
            "UPDATE hub_metadata SET value = ?1 WHERE key = ?2",
            params![unknown_archive.to_string(), format!("physical_v3_kept:{vehicle}")],
        )
        .unwrap();
    assert_held("unknown archive field with no legacy base");

    put_kept_record(&store, vehicle, &record);
    let report = store.reclaim_storage_at(1_000).unwrap();
    assert_eq!(report.reclaimed_files, 2);
    assert_eq!(report.after.import_bases.files, 2);
    for (path, bytes) in current.iter().zip(&current_bytes) {
        assert_eq!(&std::fs::read(path).unwrap(), bytes);
    }
    assert!(retained.iter().all(|path| !path.exists()));
}

#[test]
fn storage_reclaim_recognises_a_readable_legacy_replay_pair() {
    use crate::source_db_stage::SourceDbStage;

    let (_temporary, store) = try_test_store().unwrap();
    let vehicle = Uuid::from_u128(0x72);
    let (_, obsolete) = compact_replay_base(&store, vehicle, Uuid::from_u128(0x81));
    let kept = kept_dir(&store);
    let mut stage = SourceDbStage::create_physical_v3(
        &kept,
        crate::sync::physical_fragments::tests::stage_limits(),
    )
    .unwrap();
    crate::sync::physical_fragments::tests::seed_roots(&mut stage);
    stage.seal().unwrap();
    let stage_digest = stage.sealed_logical_digest().unwrap();
    let created = stage.path().to_path_buf();
    drop(stage);
    let legacy_stage = kept.join(".staging").join(format!("{vehicle}.sqlite"));
    std::fs::rename(created, &legacy_stage).unwrap();
    let legacy_source = kept.join(format!("{vehicle}.source.json"));
    let source_bytes = replay_source(&replay_binding(&store, vehicle));
    std::fs::write(&legacy_source, &source_bytes).unwrap();
    let record = PhysicalV3Kept {
        stage: stage_digest.to_string(),
        source: Sha256Digest::of_bytes(&source_bytes).to_string(),
        archive: None,
    };

    // A missing compact replacement must leave the surviving legacy pair.
    let missing = kept_record(Some((Uuid::from_u128(0x82), 20)));
    put_kept_record(&store, vehicle, &missing);
    let held = store.reclaim_storage_at(1_000).unwrap();
    assert_eq!(held.reclaimed_files, 0);
    assert!(legacy_stage.is_file());
    assert_eq!(std::fs::read(&legacy_source).unwrap(), source_bytes);

    put_kept_record(&store, vehicle, &record);
    let mut ambiguous = serde_json::to_value(&record).unwrap();
    ambiguous["archive_v2"] = serde_json::json!({"generation": Uuid::from_u128(0x81)});
    store
        .open()
        .unwrap()
        .execute(
            "UPDATE hub_metadata SET value = ?1 WHERE key = ?2",
            params![ambiguous.to_string(), format!("physical_v3_kept:{vehicle}")],
        )
        .unwrap();
    let held = store.reclaim_storage_at(1_000).unwrap();
    assert_eq!(held.reclaimed_files, 0);
    assert!(obsolete.iter().all(|path| path.is_file()));

    put_kept_record(&store, vehicle, &record);
    let report = store.reclaim_storage_at(1_000).unwrap();
    assert_eq!(report.reclaimed_files, 2);
    assert_eq!(report.after.import_bases.files, 2);
    assert!(obsolete.iter().all(|path| !path.exists()));
    let opened = SourceDbStage::open_sealed(&legacy_stage).unwrap();
    assert_eq!(opened.sealed_logical_digest().unwrap(), stage_digest);
    assert_eq!(std::fs::read(legacy_source).unwrap(), source_bytes);
}

// The second rotation follows the first head and its offer by two hours.
const READER_T0: i64 = 1_000_000_000;
const READER_OFFER_AT: i64 = READER_T0 + 10;
const READER_T1: i64 = READER_T0 + 2 * GRACE;

fn pair_reader(store: &HubStore, name: &str, now_ms: i64) -> Uuid {
    let invitation = store
        .create_pairing(name, now_ms - 1, i64::MAX)
        .expect("invitation");
    store
        .claim_pairing(invitation.pairing_id, invitation.secret(), name, now_ms)
        .expect("paired device")
        .device_id
}

/// Head A (retired at T0), head B (offered to the returning reader at
/// T0+10, retired at T1) and current head C. The offline reader is paired but
/// is never offered anything.
struct ReaderFixture {
    _temporary: tempfile::TempDir,
    store: HubStore,
    returning: Uuid,
    offline: Uuid,
    a: PendingPhysicalV3Admission,
    b: PendingPhysicalV3Admission,
    c: PendingPhysicalV3Admission,
}

impl ReaderFixture {
    fn a_expiry() -> i64 {
        READER_T0 + RETENTION
    }
    fn b_expiry() -> i64 {
        READER_T1 + RETENTION
    }
    fn lease_expiry() -> i64 {
        READER_OFFER_AT + RETENTION
    }
    fn files(&self, head: &PendingPhysicalV3Admission) -> Vec<(std::path::PathBuf, u64)> {
        chunk_files(&self.store, head)
    }
    fn names(&self, head: &PendingPhysicalV3Admission) -> Vec<String> {
        self.files(head)
            .iter()
            .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }
    fn lease_rows(&self) -> i64 {
        self.store
            .open()
            .expect("catalogue")
            .query_row("SELECT count(*) FROM device_pack_offers", [], |row| {
                row.get(0)
            })
            .expect("lease rows")
    }
    fn expired_markers(&self) -> i64 {
        self.store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT count(*) FROM hub_metadata WHERE key GLOB 'expired_pack_offer:*'",
                [],
                |row| row.get(0),
            )
            .expect("markers")
    }
    fn leased(&self, device: Uuid, head: &PendingPhysicalV3Admission, at: i64) -> bool {
        head.manifest.chunks.iter().all(|chunk| {
            self.store
                .offered_pack_for_digest_at(device, chunk.sha256, at)
                .expect("lease lookup")
                .is_some()
        })
    }
    fn retained(&self, head: &PendingPhysicalV3Admission, at: i64) -> bool {
        self.store
            .retained_physical_v3_admission_for_receipt_at(
                head.vehicle_id,
                &head.receipt_id,
                at,
                true,
            )
            .expect("retained lookup")
            .is_some()
    }
}

fn reader_fixture() -> ReaderFixture {
    let (temporary, store) = try_test_store().expect("store");
    let (_, first) = head_candidate(temporary.path(), &store, "first", 2, 1);
    let gate = store.try_acquire_publication_gate().expect("gate");
    let a = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("head A");
    let (_, second) = head_candidate(temporary.path(), &store, "second", 3, 2);
    let b = store
        .rotate_and_activate_physical_v3_admission_with_delta_at(&gate, second, None, READER_T0)
        .expect("head B");
    let returning = pair_reader(&store, "returning reader", READER_T0);
    let offline = pair_reader(&store, "offline reader", READER_T0);
    let offers = b
        .manifest
        .chunks
        .iter()
        .map(|chunk| PackOffer {
            digest: chunk.sha256,
            kind: PackOfferKind::Physical,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        store
            .record_pack_offers_at(
                returning,
                b.vehicle_id,
                &b.receipt_id,
                &offers,
                READER_OFFER_AT
            )
            .expect("offer"),
        PackOfferRecord::Recorded
    );
    let (_, third) = head_candidate(temporary.path(), &store, "third", 4, 3);
    let c = store
        .rotate_and_activate_physical_v3_admission_with_delta_at(&gate, third, None, READER_T1)
        .expect("head C");
    drop(gate);
    ReaderFixture {
        _temporary: temporary,
        store,
        returning,
        offline,
        a,
        b,
        c,
    }
}

fn without(mut hashes: BTreeMap<String, String>, names: &[String]) -> BTreeMap<String, String> {
    for name in names {
        hashes.remove(name);
    }
    hashes
}

#[test]
fn reclaim_frees_each_retired_head_exactly_at_expiry_plus_grace_and_never_touches_the_current_head()
{
    let f = reader_fixture();
    let store = &f.store;
    let all = pack_object_hashes(store);
    // The lease can never outlive the retention of the head it was issued on.
    assert!(ReaderFixture::lease_expiry() < ReaderFixture::b_expiry());

    assert!(f.retained(&f.a, ReaderFixture::a_expiry() - 1));
    assert!(!f.retained(&f.a, ReaderFixture::a_expiry()));
    // Only the reader with an offer can still fetch B's chunks.
    assert!(f.leased(f.returning, &f.b, ReaderFixture::lease_expiry() - 1));
    assert!(!f.leased(f.offline, &f.b, READER_OFFER_AT + 1));
    assert_eq!(f.lease_rows(), 3);

    // One millisecond inside A's delete grace: nothing may go.
    let inside = ReaderFixture::a_expiry() + GRACE - 1;
    assert_eq!(
        store
            .storage_census_at(inside)
            .unwrap()
            .total
            .reclaimable_files,
        0
    );
    let report = store
        .reclaim_storage_at(inside)
        .expect("reclaim inside grace");
    assert_eq!((report.reclaimed_files, report.reclaimed_bytes), (0, 0));
    assert_eq!(pack_object_hashes(store), all);

    // At expiry + grace exactly: A, and only A, is reclaimable.
    let boundary = ReaderFixture::a_expiry() + GRACE;
    let a_files = f.files(&f.a);
    let census = store.storage_census_at(boundary).unwrap();
    assert_eq!(
        census.retained_prior_heads.reclaimable_files,
        a_files.len() as u64
    );
    assert_eq!(census.total.reclaimable_bytes, bytes_of(&a_files));
    assert_eq!(census.current_heads.reclaimable_files, 0);
    let report = store.reclaim_storage_at(boundary).expect("reclaim A");
    assert_eq!(report.reclaimed_files, a_files.len() as u64);
    assert_eq!(report.reclaimed_bytes, bytes_of(&a_files));
    let after_a = without(all, &f.names(&f.a));
    assert_eq!(pack_object_hashes(store), after_a);
    assert_eq!(retained_receipts(store), vec![f.b.receipt_id.clone()]);

    // The offer has expired. B's receipt can still be resumed.
    assert!(!f.leased(f.returning, &f.b, boundary));
    assert!(!f.leased(f.offline, &f.b, boundary));
    assert!(f.retained(&f.b, boundary));
    assert!(!f.retained(&f.a, boundary));
    assert_eq!(
        f.lease_rows(),
        3,
        "lease rows are deleted only once their expiry is older than the delete grace"
    );

    // B's files outlive its receipt by the deletion grace.
    assert!(f.retained(&f.b, ReaderFixture::b_expiry() - 1));
    assert!(!f.retained(&f.b, ReaderFixture::b_expiry()));
    let report = store
        .reclaim_storage_at(ReaderFixture::b_expiry() + GRACE - 1)
        .expect("reclaim inside B's grace");
    assert_eq!(report.reclaimed_files, 0);
    assert_eq!(pack_object_hashes(store), after_a);
    let b_files = f.files(&f.b);
    let report = store
        .reclaim_storage_at(ReaderFixture::b_expiry() + GRACE)
        .expect("reclaim B");
    assert_eq!(report.reclaimed_files, b_files.len() as u64);
    assert_eq!(report.reclaimed_bytes, bytes_of(&b_files));
    let current_only = without(after_a, &f.names(&f.b));
    assert_eq!(pack_object_hashes(store), current_only);
    assert_eq!(current_only.keys().cloned().collect::<Vec<_>>(), {
        let mut names = f.names(&f.c);
        names.sort();
        names
    });
    // Rows, leases and expiry markers are gone with the files.
    assert!(retained_receipts(store).is_empty());
    assert_eq!(f.lease_rows(), 0);
    assert_eq!(f.expired_markers(), 0);
    assert_eq!(
        store
            .pending_physical_v3_admission_for_vehicle(f.c.vehicle_id)
            .unwrap(),
        Some(f.c.clone())
    );
    let again = store
        .reclaim_storage_at(ReaderFixture::b_expiry() + GRACE)
        .unwrap();
    assert_eq!((again.reclaimed_files, again.reclaimed_bytes), (0, 0));
}

#[test]
fn backup_pin_holds_an_expired_head_file_until_its_deadline_or_release() {
    for release_early in [false, true] {
        let f = reader_fixture();
        let store = &f.store;
        let a_files = f.files(&f.a);
        let pinned = f.a.manifest.chunks[0].sha256.to_string();
        let boundary = ReaderFixture::a_expiry() + GRACE;
        let pin_deadline = boundary + 5_000;
        store
            .open()
            .unwrap()
            .execute(
                "INSERT INTO backup_pack_pins (pin_id, sha256, expires_at_ms) VALUES (?1, ?2, ?3)",
                params![Uuid::from_u128(0x77).to_string(), pinned, pin_deadline],
            )
            .unwrap();

        // A is past its grace: the unpinned chunk goes, the pinned one stays
        // and is counted as an unreclaimable orphan once its row is gone.
        let census = store.storage_census_at(boundary).unwrap();
        assert_eq!(
            census.retained_prior_heads.reclaimable_files,
            a_files.len() as u64 - 1
        );
        let report = store.reclaim_storage_at(boundary).unwrap();
        assert_eq!(report.reclaimed_files, a_files.len() as u64 - 1);
        assert_eq!(report.reclaimed_bytes, bytes_of(&a_files) - a_files[0].1);
        assert!(a_files[0].0.is_file());
        assert!(a_files[1..].iter().all(|(path, _)| !path.exists()));
        assert_eq!(
            report.after.orphans,
            StorageCensusClass {
                files: 1,
                bytes: a_files[0].1,
                reclaimable_files: 0,
                reclaimable_bytes: 0
            }
        );
        // Neighbouring heads are untouched.
        for head in [&f.b, &f.c] {
            assert!(f.files(head).iter().all(|(path, _)| path.is_file()));
        }

        if release_early {
            // A finished backup deletes its pin rows; the very next reclaim
            // frees the file without waiting for the lease deadline.
            store
                .open()
                .unwrap()
                .execute(
                    "DELETE FROM backup_pack_pins WHERE pin_id = ?1",
                    [Uuid::from_u128(0x77).to_string()],
                )
                .unwrap();
            let report = store.reclaim_storage_at(boundary + 1).unwrap();
            assert_eq!(report.reclaimed_bytes, a_files[0].1);
            assert!(!a_files[0].0.exists());
        } else {
            let held = store.reclaim_storage_at(pin_deadline - 1).unwrap();
            assert_eq!((held.reclaimed_files, held.reclaimed_bytes), (0, 0));
            assert!(a_files[0].0.is_file());
            // A pin protects only while `expires_at_ms > now`.
            let freed = store.reclaim_storage_at(pin_deadline).unwrap();
            assert_eq!(
                (freed.reclaimed_files, freed.reclaimed_bytes),
                (1, a_files[0].1)
            );
            assert!(!a_files[0].0.exists());
        }
        assert!(f.files(&f.b).iter().all(|(path, _)| path.is_file()));
    }
}

fn blocked_rotation() -> (
    tempfile::TempDir,
    HubStore,
    PendingPhysicalV3Admission,
    PendingPhysicalV3Admission,
) {
    let (temporary, store) = try_test_store().expect("store");
    let (_, first) = head_candidate(temporary.path(), &store, "first", 2, 1);
    let gate = store.try_acquire_publication_gate().expect("gate");
    let predecessor = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("head A");
    let (_, second) = head_candidate(temporary.path(), &store, "second", 3, 2);
    let blocked = store
        .rotate_pending_physical_v3_admission_at(&gate, second, 1_000)
        .expect("blocked rotation");
    drop(gate);
    (temporary, store, predecessor, blocked)
}

#[test]
fn blocked_rotation_can_still_be_activated_after_a_reclaim_in_its_last_retention_millisecond() {
    let (_temporary, store, predecessor, blocked) = blocked_rotation();
    let last_ms = 1_000 + RETENTION - 1;
    let before = pack_object_hashes(&store);
    let report = store.reclaim_storage_at(last_ms).expect("reclaim");
    assert_eq!((report.reclaimed_files, report.reclaimed_bytes), (0, 0));
    assert_eq!(pack_object_hashes(&store), before);

    // Recovery after the reclaim: the predecessor is still verifiable and the
    // already committed rotation can be finished.
    let gate = store.try_acquire_publication_gate().expect("gate");
    let activated = store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            blocked.vehicle_id,
            &predecessor.receipt_id,
            last_ms,
        )
        .expect("activation after reclaim");
    drop(gate);
    assert_eq!(activated, blocked);
    assert!(matches!(
        store.physical_v3_publication_state_for_vehicle_at(blocked.vehicle_id, last_ms),
        Ok(PhysicalV3PublicationState::Public(_))
    ));
    // After activation the normal deletion grace protects the predecessor.
    let report = store
        .reclaim_storage_at(1_000 + RETENTION + GRACE - 1)
        .unwrap();
    assert_eq!(report.reclaimed_files, 0);
    let predecessor_files = chunk_files(&store, &predecessor);
    let report = store.reclaim_storage_at(1_000 + RETENTION + GRACE).unwrap();
    assert_eq!(report.reclaimed_bytes, bytes_of(&predecessor_files));
    assert!(
        chunk_files(&store, &blocked)
            .iter()
            .all(|(path, _)| path.is_file())
    );
}

/// Expiry must still refuse a blocked rotation. Reclaim must preserve its pending files.
#[test]
fn blocked_rotation_activation_is_refused_from_the_predecessor_expiry_and_its_files_wait_for_grace()
{
    let (_temporary, store, predecessor, blocked) = blocked_rotation();
    let expiry = 1_000 + RETENTION;
    let predecessor_files = chunk_files(&store, &predecessor);
    let blocked_files = chunk_files(&store, &blocked);

    let gate = store.try_acquire_publication_gate().expect("gate");
    let refused = store.activate_pending_physical_v3_rotation_at(
        &gate,
        blocked.vehicle_id,
        &predecessor.receipt_id,
        expiry,
    );
    drop(gate);
    assert!(matches!(
        refused,
        Err(StoreError::PhysicalV3AdmissionConflict)
    ));
    assert!(
        store
            .physical_v3_publication_state_for_vehicle_at(blocked.vehicle_id, expiry)
            .is_err()
    );

    // Inside the grace the predecessor's bytes are still on disk.
    let report = store.reclaim_storage_at(expiry + GRACE - 1).unwrap();
    assert_eq!(report.reclaimed_files, 0);
    assert!(predecessor_files.iter().all(|(path, _)| path.is_file()));

    let report = store.reclaim_storage_at(expiry + GRACE).unwrap();
    assert_eq!(report.reclaimed_bytes, bytes_of(&predecessor_files));
    assert!(predecessor_files.iter().all(|(path, _)| !path.exists()));
    // The blocked head itself is never reclaimed.
    assert!(blocked_files.iter().all(|(path, _)| path.is_file()));
    assert_eq!(
        store
            .pending_physical_v3_admission_for_vehicle(blocked.vehicle_id)
            .unwrap(),
        Some(blocked)
    );
}

impl ReaderFixture {
    fn advance(&self, sequence: u64, at: i64) {
        let name = format!("advance-{sequence}");
        let (_, next) = head_candidate(
            self._temporary.path(),
            &self.store,
            &name,
            sequence as u32 + 1,
            sequence,
        );
        let gate = self.store.try_acquire_publication_gate().unwrap();
        let head = self
            .store
            .rotate_and_activate_physical_v3_admission_with_delta_at(&gate, next, None, at)
            .expect("expiry maintenance cannot undo a committed rotation");
        assert_eq!(head.head_sequence, sequence);
    }
}

#[test]
fn rotation_reclaims_only_a_confirmed_expiry_after_the_full_grace() {
    let f = reader_fixture();
    let expiry = ReaderFixture::a_expiry();
    let boundary = expiry + GRACE;
    let files = f.files(&f.a);
    let b = f.files(&f.b);
    let mut slow = std::fs::File::open(&files[0].0).unwrap();
    f.advance(4, expiry);
    f.advance(5, boundary - 1);
    assert!(files.iter().all(|(p, _)| p.is_file()));
    let unrelated = write_unreferenced_pack(&f.store, 77, 9);
    f.advance(6, boundary);
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert!(files.iter().all(|(p, _)| !p.exists()));
    assert!(f.retained(&f.b, boundary));
    assert!(b.iter().all(|(p, _)| p.is_file()));
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut slow, &mut bytes).unwrap();
    assert_eq!(
        Sha256Digest::of_bytes(&bytes),
        f.a.manifest.chunks[0].sha256
    );
    assert!(
        f.store
            .packs_dir()
            .join("sha256")
            .join(format!("{unrelated}.sqlite.zst"))
            .is_file()
    );
}

#[test]
fn rotation_reclaims_a_pinned_expiry_only_after_release_and_retries_a_refusal() {
    let f = reader_fixture();
    let expiry = ReaderFixture::a_expiry();
    let boundary = expiry + GRACE;
    let files = f.files(&f.a);
    let id = Uuid::new_v4().to_string();
    let db = f.store.open().unwrap();
    db.execute(
        "INSERT INTO backup_pack_pins(pin_id, sha256, expires_at_ms) VALUES (?1,?2,?3)",
        params![
            id,
            f.a.manifest.chunks[0].sha256.to_string(),
            boundary + GRACE
        ],
    )
    .unwrap();
    f.advance(4, expiry);
    f.advance(5, boundary);
    assert!(files.iter().all(|(p, _)| p.is_file()));
    assert!(retained_receipts(&f.store).contains(&f.a.receipt_id));
    db.execute("DELETE FROM backup_pack_pins WHERE pin_id=?1", [id])
        .unwrap();
    // Simulate a failed final catalogue write. Only expired files can
    // have been unlinked. The entire receipt remains available for retry.
    db.execute_batch(
        "CREATE TRIGGER refuse_retirement BEFORE DELETE ON retained_physical_v3_admissions
         BEGIN SELECT RAISE(ABORT, 'refuse expired catalogue write'); END;",
    )
    .unwrap();
    f.advance(6, boundary + 1);
    assert!(retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert!(files.iter().all(|(p, _)| !p.exists()));
    db.execute_batch("DROP TRIGGER refuse_retirement").unwrap();
    f.advance(7, boundary + 2);
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert!(f.retained(&f.b, boundary + 2));
}

#[test]
fn rotation_reclaims_nothing_on_a_single_forward_clock_step() {
    let f = reader_fixture();
    let before = pack_object_hashes(&f.store);
    f.advance(4, READER_T1 + 7 * RETENTION);
    let after = pack_object_hashes(&f.store);
    assert!(
        before
            .iter()
            .all(|(name, hash)| after.get(name) == Some(hash))
    );
    assert_eq!(retained_receipts(&f.store).len(), 3);
}

#[test]
fn rotation_reclaims_an_expired_map_only_after_its_offer_and_handback_reservation() {
    use std::os::unix::fs::PermissionsExt;
    let f = reader_fixture();
    let expiry = ReaderFixture::a_expiry();
    let boundary = expiry + GRACE;
    let bytes = [33; 100];
    let digest = Sha256Digest::of_bytes(&bytes);
    let relative = PathBuf::from(format!("sha256/{digest}.sqlite.zst"));
    let path = f.store.packs_dir().join(&relative);
    std::fs::write(&path, bytes).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let db = f.store.open().unwrap();
    db.execute(
        "INSERT INTO prepared_map_months
         (artifact_id, vehicle_id, month, input_manifest_id, input_receipt_id,
          input_sequence, source_digest, pack_sha256, compressed_bytes, receipt_json)
         VALUES (?1, ?2, '2026-05', ?3, ?4, 1, ?5, ?6, 100, X'7B7D')",
        params![
            format!("map-month-v1.{digest}"),
            f.a.vehicle_id.to_string(),
            f.a.snapshot_id.to_string(),
            f.a.receipt_id,
            "b".repeat(64),
            digest.to_string()
        ],
    )
    .unwrap();
    // Model an older writer's outstanding lease that outlives its source.
    let deadline = boundary + 10;
    db.execute(
        "INSERT INTO device_pack_offers
         (device_id, vehicle_id, sha256, kind, generation, compressed_bytes, offered_at_ms, expires_at_ms)
         SELECT device_id, vehicle_id, ?1, 'prepared', generation, 100, ?2, ?3
           FROM device_pack_offers LIMIT 1",
        params![digest.to_string(), deadline - RETENTION, deadline],
    ).unwrap();
    f.advance(4, expiry);
    f.advance(5, boundary);
    assert!(
        f.store
            .offered_pack_for_digest_at(f.returning, digest, boundary)
            .unwrap()
            .is_some()
    );
    assert!(
        f.store
            .offered_pack_for_digest_at(f.offline, digest, boundary)
            .unwrap()
            .is_none()
    );
    let marker_key = format!("expired_pack_offer:{digest}");
    db.execute(
        "INSERT INTO hub_metadata(key,value) VALUES (?1,'1')",
        [&marker_key],
    )
    .unwrap();
    let outstanding = || {
        db.query_row(
            "SELECT (SELECT count(*) FROM device_pack_offers WHERE sha256 = ?1)
                  + (SELECT count(*) FROM hub_metadata WHERE key = ?2)",
            params![digest.to_string(), marker_key],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    f.advance(6, deadline + GRACE - 1);
    assert_eq!(outstanding(), 2);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let key = format!("{HANDBACK_CANDIDATE_PREFIX}{}", f.a.vehicle_id);
    let marker = HandbackCandidate {
        run_id: Uuid::new_v4(),
        started_at_ms: deadline,
        files: vec![relative],
    };
    db.execute(
        "INSERT INTO hub_metadata(key,value) VALUES (?1,?2)",
        params![key, serde_json::to_string(&marker).unwrap()],
    )
    .unwrap();
    f.advance(7, deadline + GRACE);
    assert_eq!(outstanding(), 2);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    db.execute("DELETE FROM hub_metadata WHERE key=?1", [key])
        .unwrap();
    f.advance(8, deadline + GRACE + 1);
    assert_eq!(outstanding(), 0);
    assert!(!path.exists());
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert_eq!(
        read_only_count(&db, "SELECT count(*) FROM prepared_map_months").unwrap(),
        0
    );
}

#[test]
fn rotation_uses_private_map_mode_only_for_prepared_months_and_preflights_the_group() {
    use std::os::unix::fs::PermissionsExt;
    let f = reader_fixture();
    let expiry = ReaderFixture::a_expiry();
    let boundary = expiry + GRACE;
    let bytes = [71; 100];
    let digest = Sha256Digest::of_bytes(&bytes);
    let path = f.store.packs_dir().join(format!("sha256/{digest}.sqlite.zst"));
    std::fs::write(&path, bytes).unwrap();
    let db = f.store.open().unwrap();
    db.execute(
        "INSERT INTO prepared_map_months
         (artifact_id, vehicle_id, month, input_manifest_id, input_receipt_id,
          input_sequence, source_digest, pack_sha256, compressed_bytes, receipt_json)
         VALUES (?1, ?2, '2026-05', ?3, ?4, 1, ?5, ?6, 100, X'7B7D')",
        params![
            format!("map-month-v1.{digest}"),
            f.a.vehicle_id.to_string(),
            f.a.snapshot_id.to_string(),
            f.a.receipt_id,
            "b".repeat(64),
            digest.to_string()
        ],
    )
    .unwrap();
    let files = f.files(&f.a);
    let chmod = |file: &std::path::Path, mode| {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let intact = || {
        assert!(retained_receipts(&f.store).contains(&f.a.receipt_id));
        assert!(files.iter().all(|(p, _)| p.is_file()));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    };
    f.advance(4, expiry);
    // Refuse a known bad companion before unlinking the first physical chunk.
    chmod(&path, 0o644);
    f.advance(5, boundary);
    intact();
    // The map writer persists its private temporary file. This permission
    // is valid only for the map, never a physical history chunk.
    chmod(&path, 0o600);
    chmod(&files[0].0, 0o600);
    f.advance(6, boundary + 1);
    intact();
    chmod(&files[0].0, 0o640);
    f.advance(7, boundary + 2);
    assert!(!path.exists());
    assert!(files.iter().all(|(p, _)| !p.exists()));
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
}

#[test]
fn rotation_skips_two_pinned_oldest_receipts_and_retries_them_after_release() {
    let f = reader_fixture();
    let db = f.store.open().unwrap();
    let retired_c = READER_T1 + 1;
    let witness = retired_c + RETENTION;
    let boundary = witness + GRACE;
    f.advance(4, retired_c);
    for head in [&f.a, &f.b] {
        db.execute(
            "INSERT INTO backup_pack_pins(pin_id, sha256, expires_at_ms) VALUES (?1, ?2, ?3)",
            params![
                Uuid::new_v4().to_string(),
                head.manifest.chunks[0].sha256.to_string(),
                boundary + GRACE
            ],
        )
        .unwrap();
    }
    f.advance(5, witness);
    f.advance(6, boundary);
    let retained = retained_receipts(&f.store);
    for head in [&f.a, &f.b] {
        assert!(retained.contains(&head.receipt_id));
        assert!(f.files(head).iter().all(|(p, _)| p.is_file()));
    }
    assert!(!retained.contains(&f.c.receipt_id));
    db.execute("DELETE FROM backup_pack_pins", []).unwrap();
    f.advance(7, boundary + 1);
    let after = retained_receipts(&f.store);
    for head in [&f.a, &f.b] {
        assert!(!after.contains(&head.receipt_id));
    }
}

/// A, B and C are all due at `boundary`, oldest first. Returns that time.
fn three_due_receipts(f: &ReaderFixture) -> i64 {
    let retired_c = READER_T1 + 1;
    let witness = retired_c + RETENTION;
    f.advance(4, retired_c);
    f.advance(5, witness);
    witness + GRACE
}

#[test]
fn rotation_passes_a_refused_oldest_receipt_and_reclaims_the_two_behind_it() {
    use std::os::unix::fs::PermissionsExt;
    let f = reader_fixture();
    let oldest = f.files(&f.a);
    let later = [f.files(&f.b), f.files(&f.c)].concat();
    let boundary = three_due_receipts(&f);
    // A history chunk is never private. Only receipt A is refused.
    let chmod = |mode| {
        std::fs::set_permissions(&oldest[0].0, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    chmod(0o600);
    f.advance(6, boundary);
    let retained = retained_receipts(&f.store);
    assert!(retained.contains(&f.a.receipt_id));
    assert!(oldest.iter().all(|(p, _)| p.is_file()));
    assert!(!retained.contains(&f.b.receipt_id) && !retained.contains(&f.c.receipt_id));
    assert!(later.iter().all(|(p, _)| !p.exists()));
    chmod(0o640);
    f.advance(7, boundary + 1);
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert!(oldest.iter().all(|(p, _)| !p.exists()));
}

#[test]
fn rotation_passes_an_owned_oldest_receipt_and_reclaims_the_two_behind_it() {
    let f = reader_fixture();
    let oldest = f.files(&f.a);
    let later = [f.files(&f.b), f.files(&f.c)].concat();
    let boundary = three_due_receipts(&f);
    // A hand-back reservation is an owner the candidate query cannot see.
    let key = format!("{HANDBACK_CANDIDATE_PREFIX}{}", f.a.vehicle_id);
    let marker = HandbackCandidate {
        run_id: Uuid::new_v4(),
        started_at_ms: boundary,
        files: vec![PathBuf::from(format!(
            "sha256/{}.sqlite.zst",
            f.a.manifest.chunks[0].sha256
        ))],
    };
    let db = f.store.open().unwrap();
    db.execute(
        "INSERT INTO hub_metadata(key,value) VALUES (?1,?2)",
        params![key, serde_json::to_string(&marker).unwrap()],
    )
    .unwrap();
    f.advance(6, boundary);
    let retained = retained_receipts(&f.store);
    assert!(retained.contains(&f.a.receipt_id));
    assert!(oldest.iter().all(|(p, _)| p.is_file()));
    assert!(!retained.contains(&f.b.receipt_id) && !retained.contains(&f.c.receipt_id));
    assert!(later.iter().all(|(p, _)| !p.exists()));
    db.execute("DELETE FROM hub_metadata WHERE key=?1", [key])
        .unwrap();
    f.advance(7, boundary + 1);
    assert!(!retained_receipts(&f.store).contains(&f.a.receipt_id));
    assert!(oldest.iter().all(|(p, _)| !p.exists()));
}
