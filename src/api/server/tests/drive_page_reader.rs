// SPDX-License-Identifier: AGPL-3.0-only

// The drive page experiment of issue #466: real in-process requests against a
// store that keeps the connection of a drive page for the next one, compared
// with the shipped store, which opens one for every page. Both read the same
// synthetic catalogue.

use super::*;
use crate::{
    api::public_query::{HUB_HTTP_PROFILE_1_4, HUB_HTTP_PROFILE_HEADER},
    data_recovery::{create_data_backup, restore_data_backup},
};
use axum::http::HeaderMap;

const DRIVES: i64 = 750;
const KEY_BYTE: u8 = 66;

fn vehicle() -> Uuid {
    Uuid::from_u128(0x466)
}

/// Write `drives` closed drives, every one with the distance `revision` and
/// the coverage that belongs to it, in one transaction.
fn write_revision(store: &HubStore, drives: i64, revision: i64) {
    let mut connection = store.open().expect("open store");
    let transaction = connection.transaction().expect("transaction");
    for id in 1..=drives {
        // Two drives share each start time, so the cursor needs the identifier.
        let mut drive = public_drive_fixture(id, (id + 1) / 2 * 1_000);
        drive.distance_km = Some(revision as f64);
        drive.start_address = Some(format!("Synthetic Street {id}"));
        transaction
            .execute(
                "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET drive_json = excluded.drive_json",
                rusqlite::params![
                    vehicle().to_string(),
                    id,
                    drive.car_id,
                    serde_json::to_string(&drive).expect("drive JSON")
                ],
            )
            .expect("drive");
        transaction
            .execute(
                "INSERT INTO drive_elevation_coverage(vehicle_id, drive_id, coverage)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT DO UPDATE SET coverage = excluded.coverage",
                rusqlite::params![vehicle().to_string(), id, coverage_of(revision)],
            )
            .expect("coverage");
    }
    transaction.commit().expect("commit");
}

fn coverage_of(revision: i64) -> &'static str {
    if revision % 2 == 0 { "complete" } else { "partial" }
}

fn seeded_store(data: &std::path::Path, drives: i64) -> HubStore {
    let store = HubStore::initialize(data).expect("store");
    seed_active_vehicle_identity(&store, Uuid::from_u128(0x467), vehicle());
    write_revision(&store, drives, 1);
    store
}

/// A second handle on the same catalogue, which keeps its drive page reader.
fn keeping_store(data: &std::path::Path) -> HubStore {
    let store = HubStore::initialize(data).expect("second handle");
    store.keep_drive_page_reader();
    store
}

type Answer = (StatusCode, HeaderMap, String);

/// The whole answer except its request identifier, which is random.
async fn get(app: &Router, query: &str, headers: &[(&str, &str)]) -> Answer {
    let mut request = Request::builder().uri(format!("/v1/vehicles/{}/drives?{query}", vehicle()));
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("in-memory response");
    let (mut parts, body) = response.into_parts();
    parts.headers.remove("x-request-id").expect("request identifier");
    let body = body.collect().await.expect("body").to_bytes().to_vec();
    (parts.status, parts.headers, String::from_utf8(body).expect("UTF-8 body"))
}

fn page_of(answer: &Answer) -> serde_json::Value {
    assert_eq!(answer.0, StatusCode::OK);
    serde_json::from_str(&answer.2).expect("page JSON")
}

/// The one revision a page of the 1.4.0 profile holds, totals and coverage.
fn revision_of(answer: &Answer) -> i64 {
    let page = page_of(answer);
    let items = page["items"].as_array().expect("items");
    let revision = items[0]["distance_km"].as_f64().expect("distance") as i64;
    for item in items {
        assert_eq!(item["distance_km"].as_f64(), Some(revision as f64));
        assert_eq!(item["elevation_coverage"], coverage_of(revision));
    }
    revision
}

const PROFILE_1_4: (&str, &str) = (HUB_HTTP_PROFILE_HEADER, HUB_HTTP_PROFILE_1_4);

#[tokio::test]
async fn kept_drive_page_reader_answers_with_the_same_bytes_and_cursors() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = seeded_store(temp.path(), DRIVES);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(temp.path());
    let fresh_app = public_query_router(store, KEY_BYTE);
    let kept_app = public_query_router(kept.clone(), KEY_BYTE);
    let mut reads = 0;
    for profile in [&[][..], &[PROFILE_1_4][..]] {
        for limit in [7, 100, 500] {
            let mut query = format!("limit={limit}");
            let mut ids = Vec::new();
            loop {
                let fresh = get(&fresh_app, &query, profile).await;
                assert_eq!(get(&kept_app, &query, profile).await, fresh, "{query}");
                reads += 1;
                let page = page_of(&fresh);
                ids.extend(
                    page["items"]
                        .as_array()
                        .expect("items")
                        .iter()
                        .map(|item| item["id"].as_i64().expect("id")),
                );
                let etag = fresh.1[header::ETAG].to_str().expect("ETag");
                let mut conditional = profile.to_vec();
                conditional.push(("if-none-match", etag));
                let unchanged = get(&fresh_app, &query, &conditional).await;
                assert_eq!(unchanged.0, StatusCode::NOT_MODIFIED);
                assert_eq!(get(&kept_app, &query, &conditional).await, unchanged);
                reads += 1;
                let Some(cursor) = page["next_cursor"].as_str() else {
                    break;
                };
                query = format!("limit={limit}&cursor={cursor}");
            }
            assert_eq!(ids, (1..=DRIVES).rev().collect::<Vec<_>>(), "limit {limit}");
        }
    }
    for (query, status) in [
        ("limit=100&from_ms=100000&to_ms=150000", StatusCode::OK),
        ("from_ms=900000000&to_ms=900000001", StatusCode::OK),
    ] {
        let fresh = get(&fresh_app, query, &[]).await;
        assert_eq!(fresh.0, status);
        assert_eq!(get(&kept_app, query, &[]).await, fresh, "{query}");
        reads += 1;
    }
    // Refused before the store is read.
    for query in ["limit=0", "from_ms=2&to_ms=1", "cursor=none"] {
        let fresh = get(&fresh_app, query, &[]).await;
        assert_eq!(fresh.0, StatusCode::BAD_REQUEST);
        assert_eq!(get(&kept_app, query, &[]).await, fresh, "{query}");
    }
    assert_eq!(kept.drive_page_reuses(), reads - 1, "every later page reused the first connection");
}

/// A commit in the middle of a page does not change it, and the next page
/// shows it although the connection is the same. A page that runs meanwhile
/// opens its own connection instead of waiting.
#[tokio::test]
async fn kept_drive_page_reader_reads_one_snapshot_per_page() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = seeded_store(temp.path(), 20);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(temp.path());
    let app = public_query_router(kept.clone(), KEY_BYTE);
    let first = get(&app, "limit=500", &[PROFILE_1_4]).await;
    assert_eq!(revision_of(&first), 1);

    let (writer, second) = (store.clone(), kept.clone());
    crate::db::before_drive_coverage_read(move || {
        write_revision(&writer, 20, 2);
        let opens = second.instrumentation().snapshot().read_only_opens;
        let page = second
            .materialised_drives_page(vehicle(), 0, i64::MAX, None, 500)
            .expect("a page beside the running one");
        assert!(page.iter().all(|drive| drive.distance_km == Some(2.0)));
        assert_eq!(second.instrumentation().snapshot().read_only_opens, opens + 1);
    });
    assert_eq!(get(&app, "limit=500", &[PROFILE_1_4]).await, first);
    assert_eq!(kept.drive_page_reuses(), 1);
    assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 2);
    assert_eq!(kept.drive_page_reuses(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn kept_drive_page_reader_keeps_up_with_a_concurrent_writer() {
    const LAST: i64 = 40;
    let temp = crate::private_tempdir().expect("temp directory");
    let store = seeded_store(temp.path(), 60);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(temp.path());
    let app = public_query_router(kept.clone(), KEY_BYTE);
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move {
                let mut seen = 1;
                while seen < LAST {
                    let revision = revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await);
                    assert!(revision >= seen, "a later page never goes back");
                    seen = revision;
                }
            })
        })
        .collect();
    let writer = tokio::task::spawn_blocking(move || {
        for revision in 2..=LAST {
            write_revision(&store, 60, revision);
        }
    });
    tokio::time::timeout(Duration::from_secs(60), async {
        writer.await.expect("writer");
        for reader in readers {
            reader.await.expect("reader");
        }
    })
    .await
    .expect("no reader and no writer is held up");
    assert!(kept.drive_page_reuses() > 0);
}

/// A restore goes to a new directory, which then takes the live one's place.
/// The kept connection still has the replaced catalogue open.
#[tokio::test]
async fn kept_drive_page_reader_leaves_a_replaced_catalogue() {
    let temp = crate::private_tempdir().expect("temp directory");
    let data = temp.path().join("data");
    let store = seeded_store(&data, 20);
    let backup = temp.path().join("backup");
    create_data_backup(&store, &backup).expect("backup");
    let restored = temp.path().join("restored");
    restore_data_backup(&backup, &restored).expect("restore");
    mark_vehicle_published(&HubStore::initialize(&restored).expect("restored store"), vehicle());

    write_revision(&store, 20, 2);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(&data);
    let app = public_query_router(kept.clone(), KEY_BYTE);
    for _ in 0..2 {
        assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 2);
    }
    assert_eq!(kept.drive_page_reuses(), 1);

    // No catalogue: the page is refused, as it is without a kept connection.
    let replaced = temp.path().join("replaced");
    fs::rename(&data, &replaced).expect("move the live directory away");
    assert!(kept.materialised_drives_page(vehicle(), 0, i64::MAX, None, 500).is_err());
    assert!(store.materialised_drives_page(vehicle(), 0, i64::MAX, None, 500).is_err());

    fs::rename(&replaced, &data).expect("put it back");
    assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 2);
    fs::rename(&data, &replaced).expect("move it away again");
    fs::rename(&restored, &data).expect("put the restored directory in its place");
    let reuses = kept.drive_page_reuses();
    let answer = get(&app, "limit=500", &[PROFILE_1_4]).await;
    assert_eq!(revision_of(&answer), 1, "the page comes from the restored catalogue");
    assert_eq!(answer, get(&public_query_router(store, KEY_BYTE), "limit=500", &[PROFILE_1_4]).await);
    assert_eq!(kept.drive_page_reuses(), reuses);
    assert_eq!(get(&app, "limit=500", &[PROFILE_1_4]).await, answer);
    assert_eq!(kept.drive_page_reuses(), reuses + 1, "the new connection is kept in turn");

    // The path checks of an open still run for a kept connection.
    fs::set_permissions(&data, fs::Permissions::from_mode(0o777)).expect("open the directory");
    let refused = kept.materialised_drives_page(vehicle(), 0, i64::MAX, None, 500);
    assert!(matches!(refused, Err(crate::db::StoreError::UnsafeDataDir(_))), "{refused:?}");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("close it again");
}

/// An idle kept connection holds no transaction, so the final checkpoint of a
/// stopping Hub completes beside it. It is read-only and may close last, which
/// leaves an empty log behind: `CatalogueHold` closes before that checkpoint
/// for the same reason, and a shipped reader would have to as well.
#[tokio::test]
async fn kept_drive_page_reader_lets_the_hub_stop() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = seeded_store(temp.path(), 20);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(temp.path());
    let app = public_query_router(kept.clone(), KEY_BYTE);
    assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 1);
    write_revision(&store, 20, 2);
    let wal = temp.path().join("hub.sqlite-wal");
    let wal_bytes = || fs::metadata(&wal).map(|metadata| metadata.len()).ok();
    assert!(wal_bytes().expect("log with the new revision") > 0);

    store.checkpoint_catalogue_for_immutable_read().expect("final checkpoint");
    assert_eq!(wal_bytes(), Some(0), "the kept connection holds the empty log");
    assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 2);
    assert_eq!(kept.drive_page_reuses(), 1);
    drop((app, kept, store));
    assert_eq!(wal_bytes(), Some(0));
    HubStore::open_immutable_read_only(temp.path())
        .expect("the stopped catalogue")
        .verify_immutable_snapshot_unchanged()
        .expect("unchanged");
    let restarted = HubStore::initialize(temp.path()).expect("restart");
    assert_eq!(wal_bytes(), None, "the next writer to close last removes the log");
    let app = public_query_router(restarted, KEY_BYTE);
    assert_eq!(revision_of(&get(&app, "limit=500", &[PROFILE_1_4]).await), 2);
}

/// Prints the time of a paired client's whole in-process request with and
/// without a kept connection. It asserts no time:
/// `CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo test --locked --lib measure_drive_page_requests -- --ignored --nocapture`
/// (`build.rs` refuses a test build with the release profile).
#[tokio::test]
#[ignore = "a measurement, not a check"]
async fn measure_drive_page_requests() {
    const RUNS: usize = 3;
    const READS: usize = 200;
    let temp = crate::private_tempdir().expect("temp directory");
    let store = seeded_store(temp.path(), DRIVES);
    mark_vehicle_published(&store, vehicle());
    let kept = keeping_store(temp.path());
    // Serve holds its catalogue open too.
    let _hold = store.hold_catalogue().expect("catalogue hold");
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis(),
    )
    .expect("timestamp");
    let invitation = store.create_pairing("synthetic", now - 1, now + 60_000).expect("pairing");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "synthetic client", now)
        .expect("bearer");
    let bearer = format!("Bearer {}", access.access_token.as_bearer());
    let key = CursorKey::from_bytes([KEY_BYTE; 32]);
    let apps = [paired_router(store.clone(), &key), paired_router(kept.clone(), &key)];
    let headers = [("authorization", bearer.as_str()), PROFILE_1_4];
    for limit in [1, 100, 500] {
        let query = format!("limit={limit}");
        let expected = get(&apps[0], &query, &headers).await;
        assert_eq!(expected.0, StatusCode::OK);
        assert_eq!(get(&apps[1], &query, &headers).await, expected);
        for (label, handle) in [("fresh", &store), ("kept", &kept)] {
            let before = handle.instrumentation().snapshot();
            let app = if label == "fresh" { &apps[0] } else { &apps[1] };
            get(app, &query, &headers).await;
            let after = handle.instrumentation().snapshot();
            println!(
                "limit={limit} {label}: read_only_opens={} writable_opens={}",
                after.read_only_opens - before.read_only_opens,
                after.writable_opens - before.writable_opens
            );
        }
        for run in 1..=RUNS {
            let mut times = [Vec::new(), Vec::new()];
            for read in 0..READS {
                // Alternate which one goes first.
                for side in [read % 2, 1 - read % 2] {
                    let start = std::time::Instant::now();
                    let answer = get(&apps[side], &query, &headers).await;
                    times[side].push(start.elapsed());
                    assert_eq!(answer, expected);
                }
            }
            for (label, mut times) in ["fresh", "kept"].into_iter().zip(times) {
                times.sort_unstable();
                println!(
                    "limit={limit} run={run} {label}: median={:?} p95={:?}",
                    times[READS / 2],
                    times[READS * 95 / 100]
                );
            }
        }
    }
}
