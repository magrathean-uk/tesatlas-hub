// SPDX-License-Identifier: AGPL-3.0-only

//! hub-sync-v1@1.9.0 through the paired router: a client that selects the
//! profile gets the stable manifest of the head and its chunks (per digest
//! and in a bundle); every other request reads what it read before; an
//! unknown selector gets the empty no-store `406`; and a rebuilt head reuses
//! the stable chunks of the months it did not change.

use super::pack_delivery::{Phone, authorised_get, body as bundle_body, pack_path, pair_phone};
use super::*;
use crate::{
    hub_pack::{ProjectionFixedNumericV2_2, ProjectionFloat64BitsV2_2},
    protocol::ProtocolLimits,
    source_db_stage::{SourceDbStage, SourceDbStageLimits, SourceDbStageTable},
    sync::physical_fragments::tests::{
        physical_drive, physical_position, registered_admission_binding, seed_roots, seed_updates,
    },
    sync::physical_publication::{
        PhysicalV3Publication, PhysicalV3PublicationKind, SourceDbPhysicalPublicationError,
        TEST_STABLE_CHUNK_LIMIT, TEST_STABLE_CHUNKS, publish_sealed_physical_v3_stage,
    },
};

const AMBIGUOUS: &str = "hub-sync-v1@1.8.0";
const STABLE: &str = "hub-sync-v1@1.9.0";

/// Builds stable chunks on this thread while it lives.
struct StableChunksOn;

impl StableChunksOn {
    fn new() -> Self {
        TEST_STABLE_CHUNKS.with(|cell| cell.set(Some(true)));
        Self
    }
}

impl Drop for StableChunksOn {
    fn drop(&mut self) {
        TEST_STABLE_CHUNKS.with(|cell| cell.set(None));
        TEST_STABLE_CHUNK_LIMIT.with(|cell| cell.set(None));
    }
}

/// A synthetic history of whole UTC months from 2024-01: drives and the
/// positions they own. `revised_month` re-projects one month's positions
/// (another battery level), and `extra_day` adds the rows of one more day in
/// the last month.
#[derive(Clone, Copy)]
struct History {
    months: i64,
    positions_per_month: i64,
    drives_per_month: i64,
    revised_month: Option<i64>,
    extra_day: bool,
}

const PG_EPOCH_UNIX_DAYS: i64 = 10_957;
const MICROS_PER_DAY: i64 = 86_400_000_000;

fn unix_days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn pg_us(index: i64, day: i64, second: i64) -> i64 {
    let (year, month) = (2024 + index / 12, index % 12 + 1);
    (unix_days(year, month, day) - PG_EPOCH_UNIX_DAYS) * MICROS_PER_DAY + second * 1_000_000
}

fn position(id: i64, drive_id: i64, date_pg_us: i64, level: i64) -> crate::source_db_projection::SourceDbPositionPhysicalV2_2 {
    let mut position = physical_position();
    position.id = i32::try_from(id).expect("position id");
    position.drive_id = Some(i32::try_from(drive_id).expect("drive id"));
    position.date_pg_us = date_pg_us;
    position.latitude_e6 = ProjectionFixedNumericV2_2::Finite(51_000_000 + (id * 7_919) % 400_000);
    position.longitude_e6 = ProjectionFixedNumericV2_2::Finite(-1_000_000 + (id * 104_729) % 900_000);
    position.odometer = Some(ProjectionFloat64BitsV2_2((10_000.0 + id as f64 * 0.137).to_bits()));
    position.battery_level = Some(i16::try_from(level % 100).expect("level"));
    position
}

fn history_stage(root: &std::path::Path, name: &str, history: History) -> SourceDbStage {
    let mut stage = SourceDbStage::create_physical_v3(
        root.join(name),
        SourceDbStageLimits {
            max_rows: 1_000_000,
            max_stage_bytes: 1024 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("physical stage");
    seed_roots(&mut stage);
    let mut drives = Vec::new();
    let mut positions = Vec::new();
    for index in 0..history.months {
        let revised = i64::from(history.revised_month == Some(index));
        for n in 0..history.drives_per_month {
            let id = index * history.drives_per_month + n + 1;
            let mut drive = physical_drive();
            drive.id = i32::try_from(id).expect("drive id");
            drive.start_date_pg_us = pg_us(index, 1 + n % 25, 100 + n);
            drive.end_date_pg_us = Some(drive.start_date_pg_us + 600_000_000);
            drive.start_position_id = None;
            drives.push((id, drive));
        }
        for n in 0..history.positions_per_month {
            let id = index * history.positions_per_month + n + 1;
            let drive_id = index * history.drives_per_month + n % history.drives_per_month + 1;
            positions.push((id, position(id, drive_id, pg_us(index, 1 + n % 25, n % 80_000), n + revised)));
        }
    }
    if history.extra_day {
        let last = history.months - 1;
        let drive_id = history.months * history.drives_per_month + 1;
        let mut drive = physical_drive();
        drive.id = i32::try_from(drive_id).expect("drive id");
        drive.start_date_pg_us = pg_us(last, 27, 10);
        drive.end_date_pg_us = Some(drive.start_date_pg_us + 600_000_000);
        drive.start_position_id = None;
        drives.push((drive_id, drive));
        for n in 0..90 {
            let id = history.months * history.positions_per_month + n + 1;
            positions.push((id, position(id, drive_id, pg_us(last, 27, 20 + n), n)));
        }
    }
    for page in positions.chunks(2_000) {
        stage
            .insert_page_parallel(SourceDbStageTable::Positions, page.iter().cloned())
            .expect("positions");
    }
    stage
        .insert_page_parallel(SourceDbStageTable::Drives, drives)
        .expect("drives");
    if history.months != 0 {
        seed_updates(&mut stage, &[1]);
    }
    stage.seal().expect("sealed stage");
    stage
}

struct Hub {
    store: HubStore,
    key: CursorKey,
    app: Router,
    phone: Phone,
    vehicle_id: Uuid,
    binding: crate::hub_pack::ProjectionBinding,
    temp: tempfile::TempDir,
}

fn hub() -> Hub {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x18; 32]);
    let binding = registered_admission_binding(&store);
    let app = paired_router(store.clone(), &key);
    let phone = pair_phone(&store, "phone");
    Hub {
        vehicle_id: binding.vehicle_id,
        store,
        key,
        app,
        phone,
        binding,
        temp,
    }
}

impl Hub {
    async fn publish(&self, name: &str, history: History) -> crate::db::PendingPhysicalV3Admission {
        let stage = history_stage(self.temp.path(), name, history);
        publish_sealed_physical_v3_stage(&self.store, &self.key, self.binding.clone(), stage)
            .await
            .expect("published head")
            .admission
    }

    async fn manifest(&self, headers: &[(&str, &str)]) -> Response {
        let mut request = Request::builder()
            .uri(format!("/v1/vehicles/{}/sync/manifest", self.vehicle_id))
            .header(header::AUTHORIZATION, format!("Bearer {}", self.phone.bearer));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        self.app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn selected(&self, profile: &str) -> Response {
        self.manifest(&[(SYNC_PROFILE_HEADER, profile), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")])
            .await
    }

    async fn get(&self, uri: &str) -> Response {
        self.app
            .clone()
            .oneshot(authorised_get(uri, &self.phone.bearer))
            .await
            .unwrap()
    }
}

async fn bytes_of(response: Response) -> Vec<u8> {
    response.into_body().collect().await.unwrap().to_bytes().to_vec()
}

/// `(digest, compressed_bytes)` of each chunk of a signed manifest.
fn chunk_list(manifest: &serde_json::Value) -> Vec<(Sha256Digest, u64)> {
    manifest["chunks"]
        .as_array()
        .expect("chunks")
        .iter()
        .enumerate()
        .map(|(index, chunk)| {
            assert_eq!(chunk["chunk_index"], index, "chunks are numbered from 0 without gaps");
            let pack = &chunk["pack"];
            let digest: Sha256Digest = pack["sha256"].as_str().unwrap().parse().unwrap();
            assert_eq!(pack["object_name"], format!("{digest}.sqlite.zst"));
            (digest, pack["compressed_bytes"].as_u64().unwrap())
        })
        .collect()
}

/// The `hub_pack_metadata` keys and values of a compressed pack.
fn pack_metadata(compressed: &[u8], scratch: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    let decoded = zstd::stream::decode_all(compressed).expect("zstd pack");
    let path = scratch.join(format!("{}.sqlite", Sha256Digest::of_bytes(compressed)));
    std::fs::write(&path, decoded).expect("decoded pack");
    let connection = rusqlite::Connection::open(&path).expect("pack database");
    let mut statement = connection
        .prepare("SELECT key, value FROM hub_pack_metadata")
        .expect("metadata");
    statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .expect("metadata rows")
        .map(|row| row.expect("metadata row"))
        .collect()
}

/// Frames of a bundle body: (chunk index, digest).
fn bundle_digests(mut bytes: &[u8]) -> Vec<(u32, Sha256Digest)> {
    let mut frames = Vec::new();
    while !bytes.is_empty() {
        let index = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
        let length = usize::try_from(u64::from_be_bytes(bytes[4..12].try_into().unwrap())).unwrap();
        let digest = Sha256Digest::of_bytes(&bytes[44..44 + length]);
        assert_eq!(digest.as_bytes(), &bytes[12..44], "a frame carries the digest of its pack");
        frames.push((index, digest));
        bytes = &bytes[44 + length..];
    }
    frames
}

const SMALL: History = History {
    months: 6,
    positions_per_month: 300,
    drives_per_month: 6,
    revised_month: None,
    extra_day: false,
};

/// Two months, for the tests that need only a last month that changes and an
/// earlier one that does not.
const TINY: History = History {
    months: 2,
    positions_per_month: 60,
    drives_per_month: 2,
    revised_month: None,
    extra_day: false,
};

#[tokio::test]
async fn a_1_9_client_gets_the_stable_manifest_and_its_chunks() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("head", SMALL).await;
    let signing = ManifestSigning::from_cursor_key(&hub.key);
    let head_bound = signing.signed_physical_manifest_document(&head).unwrap();

    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::OK);
    let stable_raw = bytes_of(response).await;
    let stable: serde_json::Value = serde_json::from_slice(&stable_raw).unwrap();
    let bound: serde_json::Value = serde_json::from_slice(&head_bound).unwrap();
    // The same head: identity members are the head-bound manifest's.
    for member in ["manifest_id", "receipt_id", "vehicle_id", "kind", "schema_version", "sequence"] {
        assert_eq!(stable[member], bound[member], "{member}");
    }
    let signature = &stable["signature"];
    assert_eq!(signature["key_id"], signing.key_id());
    let mut payload = stable.clone();
    payload.as_object_mut().unwrap().remove("signature");
    assert_eq!(
        signature["signed_payload_sha256"],
        Sha256Digest::of_bytes(&serde_jcs::to_vec(&payload).unwrap()).to_string()
    );

    // One chunk per month and table group, none of them a head-bound pack.
    let chunks = chunk_list(&stable);
    let bound_chunks = chunk_list(&bound);
    assert!(chunks.len() >= SMALL.months as usize, "{} chunks", chunks.len());
    assert!(chunks.iter().all(|chunk| !bound_chunks.contains(chunk)));
    let scratch = hub.temp.path().join("decoded");
    std::fs::create_dir_all(&scratch).unwrap();
    for (digest, bytes) in &chunks {
        let response = hub.get(&pack_path(*digest)).await;
        assert_eq!(response.status(), StatusCode::OK, "stable chunk {digest}");
        let pack = bytes_of(response).await;
        assert_eq!(pack.len() as u64, *bytes);
        assert_eq!(Sha256Digest::of_bytes(&pack), *digest);
        let metadata = pack_metadata(&pack, &scratch);
        assert_eq!(metadata["chunk_scope"], "stable_v1");
        assert_eq!(metadata["publication_scope"], "hub_sync_v1_8_physical_stable");
        for key in ["snapshot_id", "ordinal", "base_sequence", "head_sequence"] {
            assert!(!metadata.contains_key(key), "{key} must not be in a stable chunk");
        }
        assert_eq!(metadata["vehicle_id"], hub.vehicle_id.to_string());
    }

    // The bundle of the manifest follows the stable manifest the device holds.
    let bundle_uri = format!("/v1/vehicles/{}/sync/bundle?manifest_id={}", hub.vehicle_id, head.snapshot_id);
    let response = hub.get(&bundle_uri).await;
    assert_eq!(response.status(), StatusCode::OK);
    let frames = bundle_digests(&bundle_body(response).await);
    assert_eq!(
        frames,
        chunks.iter().enumerate().map(|(index, (digest, _))| (index as u32, *digest)).collect::<Vec<_>>()
    );
    // After a head-bound manifest of the same head, the bundle streams its packs.
    assert_eq!(hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await.status(), StatusCode::OK);
    let frames = bundle_digests(&bundle_body(hub.get(&bundle_uri).await).await);
    assert_eq!(
        frames,
        bound_chunks.iter().enumerate().map(|(index, (digest, _))| (index as u32, *digest)).collect::<Vec<_>>()
    );
    // And the stable one again after another stable manifest.
    assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
    let frames = bundle_digests(&bundle_body(hub.get(&bundle_uri).await).await);
    assert_eq!(frames.len(), chunks.len());
    assert_eq!(frames[0].1, chunks[0].0);

    // Reclaim keeps every stable chunk of the served head.
    hub.store.reclaim_storage().expect("reclaim");
    for (digest, _) in &chunks {
        let response = hub.get(&pack_path(*digest)).await;
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "{digest} survives reclaim"
        );
        assert_eq!(Sha256Digest::of_bytes(&bytes_of(response).await), *digest);
    }
}

#[tokio::test]
async fn clients_that_do_not_select_1_8_read_what_they_read_before() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("head", SMALL).await;
    let signing = ManifestSigning::from_cursor_key(&hub.key);
    let head_bound = signing.signed_physical_manifest_document(&head).unwrap();
    let stable_digests: Vec<_> = hub
        .store
        .physical_v3_stable_chunks(hub.vehicle_id, head.snapshot_id)
        .unwrap()
        .expect("the head has stable chunks")
        .iter()
        .map(|chunk| chunk.sha256.to_string())
        .collect();

    // 1.3 and 1.4 selections: exactly the signed head-bound document.
    for profile in [HUB_SYNC_PROFILE_ID, hub_sync_v1::HUB_SYNC_PROFILE_14] {
        let response = hub.selected(profile).await;
        assert_eq!(response.status(), StatusCode::OK, "{profile}");
        assert_eq!(bytes_of(response).await, head_bound, "{profile}");
    }
    // No selector: the legacy answer, naming no stable chunk.
    let plain = hub.manifest(&[]).await;
    let plain_status = plain.status();
    let plain = String::from_utf8(bytes_of(plain).await).unwrap();
    assert!(stable_digests.iter().all(|digest| !plain.contains(digest.as_str())));
    let schema_only = hub.manifest(&[(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")]).await;
    assert_eq!(schema_only.status(), plain_status);
    let schema_only = String::from_utf8(bytes_of(schema_only).await).unwrap();
    assert!(stable_digests.iter().all(|digest| !schema_only.contains(digest.as_str())));
}

#[tokio::test]
async fn an_unknown_or_malformed_selector_gets_the_empty_no_store_406() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    hub.publish("head", SMALL).await;
    let refusals: [&[(&str, &str)]; 8] = [
        &[(SYNC_PROFILE_HEADER, AMBIGUOUS), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
        &[(SYNC_PROFILE_HEADER, STABLE), (SYNC_PROFILE_HEADER, AMBIGUOUS), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
        &[(SYNC_PROFILE_HEADER, STABLE), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2"), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
        &[(SYNC_PROFILE_HEADER, "hub-sync-v1@1.10.0"), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
        &[(SYNC_PROFILE_HEADER, "hub-sync-v1@1.8.1"), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
        &[(SYNC_PROFILE_HEADER, STABLE)],
        &[(SYNC_PROFILE_HEADER, STABLE), (SUPPORTED_SCHEMAS_HEADER, "2.2")],
        &[(SYNC_PROFILE_HEADER, STABLE), (SYNC_PROFILE_HEADER, STABLE), (SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")],
    ];
    for headers in refusals {
        // The same answer every time: a client falls back, it never retries.
        for _ in 0..3 {
            let response = hub.manifest(headers).await;
            assert_eq!(response.status(), StatusCode::NOT_ACCEPTABLE, "{headers:?}");
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store", "{headers:?}");
            assert!(response.headers().get(header::RETRY_AFTER).is_none(), "{headers:?}");
            assert!(bytes_of(response).await.is_empty(), "{headers:?}");
        }
    }
}

#[tokio::test]
async fn a_head_without_stable_chunks_refuses_1_9_and_keeps_1_4() {
    // Stable chunks off: a head published before this release.
    let hub = hub();
    let head = hub.publish("head", SMALL).await;
    assert!(hub.store.physical_v3_stable_chunks(hub.vehicle_id, head.snapshot_id).unwrap().is_none());
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(bytes_of(response).await.is_empty());
    // The fallback selector the client used before still answers.
    assert_eq!(hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await.status(), StatusCode::OK);
}

/// Bytes of `after` whose digest `before` already named, and all bytes of `after`.
fn reused(before: &[(Sha256Digest, u64)], after: &[(Sha256Digest, u64)]) -> (u64, u64) {
    let held: std::collections::HashSet<_> = before.iter().map(|(digest, _)| *digest).collect();
    let total = after.iter().map(|(_, bytes)| bytes).sum();
    let reused = after.iter().filter(|(digest, _)| held.contains(digest)).map(|(_, bytes)| bytes).sum();
    (reused, total)
}

#[tokio::test]
async fn a_revision_rebuild_reuses_the_stable_chunks_of_unchanged_months() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let history = SMALL;
    let first = hub.publish("first", history).await;
    let stable_first = chunk_list(&serde_json::from_slice(&bytes_of(hub.selected(STABLE).await).await).unwrap());
    let signing = ManifestSigning::from_cursor_key(&hub.key);
    let bound_first =
        chunk_list(&serde_json::from_slice(&signing.signed_physical_manifest_document(&first).unwrap()).unwrap());

    // The projection revision is bumped: the whole history is projected again
    // into a fresh stage, and one more day of rows has arrived meanwhile.
    let second = hub
        .publish("rebuilt", History { extra_day: true, ..history })
        .await;
    assert_ne!(second.snapshot_id, first.snapshot_id);
    assert!(second.head_sequence > first.head_sequence);
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::OK);
    let stable_second: serde_json::Value = serde_json::from_slice(&bytes_of(response).await).unwrap();
    assert_eq!(stable_second["manifest_id"], second.snapshot_id.to_string());
    let stable_second = chunk_list(&stable_second);
    let bound_second =
        chunk_list(&serde_json::from_slice(&signing.signed_physical_manifest_document(&second).unwrap()).unwrap());

    let (stable_reused, stable_total) = reused(&stable_first, &stable_second);
    let (bound_reused, bound_total) = reused(&bound_first, &bound_second);
    eprintln!(
        "revision rebuild: stable {} chunks, reuses {stable_reused} of {stable_total} bytes; head-bound {} chunks, reuses {bound_reused} of {bound_total} bytes",
        stable_second.len(),
        bound_second.len(),
    );
    assert_eq!(bound_reused, 0, "a head-bound pack is never the pack of the next head");
    // The new day is in the last month: only its drive chunk and its position
    // chunk are new, and every other chunk is the same object as before.
    assert_eq!(stable_second.len(), stable_first.len());
    let added = stable_second.iter().filter(|chunk| !stable_first.contains(chunk)).count();
    assert_eq!(added, 2, "{added} chunks changed");

    // A revision that changed the rows of one month changes only its chunks.
    let third = hub
        .publish("revised", History { extra_day: true, revised_month: Some(3), ..history })
        .await;
    assert_ne!(third.snapshot_id, second.snapshot_id);
    let stable_third = chunk_list(&serde_json::from_slice(&bytes_of(hub.selected(STABLE).await).await).unwrap());
    let (third_reused, third_total) = reused(&stable_second, &stable_third);
    let changed = stable_third.iter().filter(|chunk| !stable_second.contains(chunk)).count();
    eprintln!(
        "one revised month: reuses {third_reused} of {third_total} bytes ({:.2} %), {changed} chunks changed",
        third_reused as f64 * 100.0 / third_total as f64
    );
    assert!((1..=2).contains(&changed), "{changed} chunks changed");

    // The device that was offered a chunk of an earlier head still fetches it
    // under its lease after the rotation.
    let gone = stable_first
        .iter()
        .find(|chunk| !stable_third.contains(chunk))
        .expect("a chunk of the first head left");
    assert_eq!(hub.get(&pack_path(gone.0)).await.status(), StatusCode::OK);
    // Another device that was never offered it does not.
    let other = pair_phone(&hub.store, "other");
    let response = hub.app.clone().oneshot(authorised_get(&pack_path(gone.0), &other.bearer)).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn unwitnessed_stable_manifest_and_bundle_are_declined_but_offered_pack_remains_available() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("witness-fallback", SMALL).await;
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::OK);
    let manifest: serde_json::Value = serde_json::from_slice(&bytes_of(response).await).unwrap();
    let digest = chunk_list(&manifest)[0].0;
    let bundle = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );
    assert_eq!(hub.get(&bundle).await.status(), StatusCode::OK);
    hub.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM hub_metadata WHERE key = ?1",
            [format!(
                "physical_v3_stable_witness:{}:{}",
                hub.vehicle_id, head.snapshot_id
            )],
        )
        .unwrap();
    assert_eq!(hub.get(&bundle).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(hub.get(&pack_path(digest)).await.status(), StatusCode::OK);
    assert_eq!(
        hub.selected(STABLE).await.status(),
        StatusCode::NOT_ACCEPTABLE
    );
    assert_eq!(
        hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14)
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn missing_or_corrupt_stable_object_declines_manifest_before_offer() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("broken-object", SMALL).await;
    let chunks = hub
        .store
        .physical_v3_stable_chunks(hub.vehicle_id, head.snapshot_id)
        .unwrap()
        .unwrap();
    let chunk = chunks[0];
    let path = hub
        .store
        .packs_dir()
        .join("sha256")
        .join(format!("{}.sqlite.zst", chunk.sha256));
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        hub.selected(STABLE).await.status(),
        StatusCode::NOT_ACCEPTABLE
    );
    let mut corrupt = bytes;
    corrupt[0] ^= 1;
    std::fs::write(&path, corrupt).unwrap();
    assert_eq!(
        hub.selected(STABLE).await.status(),
        StatusCode::NOT_ACCEPTABLE
    );
    assert_eq!(
        hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14)
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn interrupted_bundle_after_restart_follows_last_signed_selection_even_with_two_offer_sets() {
    let _stable = StableChunksOn::new();
    let mut hub = hub();
    let head = hub.publish("restart", SMALL).await;
    let uri = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );
    for (selector, expire) in [
        (hub_sync_v1::HUB_SYNC_PROFILE_14, false),
        (STABLE, false),
        (hub_sync_v1::HUB_SYNC_PROFILE_14, true),
        (STABLE, true),
    ] {
        let response = hub.selected(selector).await;
        assert_eq!(response.status(), StatusCode::OK);
        let manifest: serde_json::Value =
            serde_json::from_slice(&bytes_of(response).await).unwrap();
        let expected = chunk_list(&manifest);
        let from = usize::from(expected.len() > 1);
        let first = hub.get(&uri).await;
        assert_eq!(first.status(), StatusCode::OK);
        drop(first); // connection gone before completion
        if expire {
            // More than a week with the same source head. Its current
            // objects still exist after the device's retention leases end.
            hub.store.open().unwrap().execute(
                "UPDATE device_pack_offers SET offered_at_ms=1, expires_at_ms=604800001, expired=1",
                [],
            ).unwrap();
            hub.store.reclaim_storage().unwrap();
        }
        hub.store = HubStore::initialize(hub.temp.path().join("store")).unwrap();
        hub.app = paired_router(hub.store.clone(), &hub.key);
        let resume = hub.get(&format!("{uri}&from_chunk={from}")).await;
        assert_eq!(
            resume.status(),
            StatusCode::OK,
            "{selector}, expired {expire}"
        );
        let frames = bundle_digests(&bundle_body(resume).await);
        assert_eq!(
            frames,
            expected
                .iter()
                .enumerate()
                .skip(from)
                .map(|(i, (digest, _))| (i as u32, *digest))
                .collect::<Vec<_>>(),
            "resumed the wrong manifest for {selector}, expired {expire}"
        );
    }
}

#[tokio::test]
async fn legacy_bundle_with_two_possible_manifests_never_returns_an_empty_success() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("legacy-resume", SMALL).await;
    let uri = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );
    let bound = hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await;
    assert_eq!(bound.status(), StatusCode::OK);
    let bound = chunk_list(&serde_json::from_slice(&bytes_of(bound).await).unwrap());
    let stable = hub.selected(STABLE).await;
    assert_eq!(stable.status(), StatusCode::OK);
    let stable = chunk_list(&serde_json::from_slice(&bytes_of(stable).await).unwrap());
    assert!(stable.len() > bound.len());

    // Older publishers retained both lease sets but kept the last choice
    // in memory. On upgrade the two signed documents share a snapshot id.
    hub.store
        .open()
        .unwrap()
        .execute("DELETE FROM device_bundle_selections", [])
        .unwrap();
    let resume = format!("{uri}&from_chunk={}", bound.len());
    for path in [&resume, &uri] {
        let response = hub.get(path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(bytes_of(response).await.is_empty());
    }
    // The reader can keep all verified frames and complete by digest.
    for (digest, _) in &stable {
        let response = hub.get(&pack_path(*digest)).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(Sha256Digest::of_bytes(&bytes_of(response).await), *digest);
    }
    assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
    let frames = bundle_digests(&bundle_body(hub.get(&resume).await).await);
    assert_eq!(frames.len(), stable.len() - bound.len());
    assert_eq!(frames[0].1, stable[bound.len()].0);
}

#[tokio::test]
async fn a_rollback_writer_cannot_leave_a_stale_bundle_choice_on_reupgrade() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("rollback-resume", SMALL).await;
    let uri = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );
    let old = hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await;
    assert_eq!(old.status(), StatusCode::OK);
    let pack = chunk_list(&serde_json::from_slice(&bytes_of(old).await).unwrap())[0].0;
    assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);

    // A current rebase can renew the same object without selecting it.
    let offers = [crate::db::PackOffer {
        digest: pack,
        kind: crate::db::PackOfferKind::Physical,
    }];
    let recorded = hub
        .store
        .record_pack_offers_at(
            hub.phone.device_id,
            hub.vehicle_id,
            &head.receipt_id,
            &offers,
            current_epoch_ms().unwrap(),
        )
        .unwrap();
    assert!(matches!(recorded, crate::db::PackOfferRecord::Recorded));
    let stable = bundle_digests(&bundle_body(hub.get(&uri).await).await);
    assert_ne!(stable[0].1, pack);

    // An older binary hands out the bound shape again. Like the real
    // upsert, this may extend a lease without changing its first timestamp.
    hub.store
        .open()
        .unwrap()
        .execute(
            "INSERT INTO device_pack_offers SELECT * FROM device_pack_offers WHERE sha256=?1
         ON CONFLICT(device_id, vehicle_id, sha256) DO UPDATE SET
             expires_at_ms=excluded.expires_at_ms+1",
            [pack.to_string()],
        )
        .unwrap();
    assert_eq!(hub.get(&uri).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14)
            .await
            .status(),
        StatusCode::OK
    );
    let frames = bundle_digests(&bundle_body(hub.get(&uri).await).await);
    assert_eq!(frames[0].1, pack);
}

#[tokio::test]
async fn an_ambiguous_reader_cannot_be_sent_a_multi_chunk_roots_first_layout() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("head", SMALL).await;
    let fallback = hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await;
    let bound = chunk_list(&serde_json::from_slice(&bytes_of(fallback).await).unwrap());
    let uri = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );

    let refused = hub.selected(AMBIGUOUS).await;
    assert_eq!(refused.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(refused.headers()[header::CACHE_CONTROL], "no-store");
    assert!(!refused.headers().contains_key(header::RETRY_AFTER));
    assert!(bytes_of(refused).await.is_empty());
    let frames = bundle_digests(&bundle_body(hub.get(&uri).await).await);
    assert_eq!(frames.len(), bound.len());
    for ((index, digest), (ordinal, actual)) in bound.iter().enumerate().zip(frames) {
        assert_eq!((index as u32, digest.0), (ordinal, actual));
    }
    let selected = hub.selected(STABLE).await;
    assert_eq!(selected.status(), StatusCode::OK);
    let expected = chunk_list(&serde_json::from_slice(&bytes_of(selected).await).unwrap());
    assert!(expected.len() > 1);
    assert_eq!(
        hub.selected(AMBIGUOUS).await.status(),
        StatusCode::NOT_ACCEPTABLE
    );
    let frames = bundle_digests(&bundle_body(hub.get(&uri).await).await);
    assert_eq!(
        frames,
        expected
            .iter()
            .enumerate()
            .map(|(i, c)| (i as u32, c.0))
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn both_readers_can_select_the_same_verified_roots_only_stage() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    hub.publish("roots", History { months: 0, ..SMALL }).await;
    let previous = hub.selected(AMBIGUOUS).await;
    assert_eq!(previous.status(), StatusCode::OK);
    let current = hub.selected(STABLE).await;
    assert_eq!(current.status(), StatusCode::OK);
    let common = bytes_of(previous).await;
    assert_eq!(
        chunk_list(&serde_json::from_slice(&common).unwrap()).len(),
        1
    );
    assert_eq!(common, bytes_of(current).await);
}

/// The catalogue records a full head of 1,771 chunks and refuses one more, in the
/// recorder and in the table itself.
#[tokio::test]
async fn the_catalogue_records_a_full_head_of_stable_chunks_and_none_above_it() {
    let hub = hub();
    let packs = hub.store.packs_dir().join("sha256");
    std::fs::create_dir_all(&packs).unwrap();
    let chunks = (0..1772_u32)
        .map(|ordinal| {
            let sha256 = Sha256Digest::of_bytes(&ordinal.to_be_bytes());
            std::fs::write(packs.join(format!("{sha256}.sqlite.zst")), [0]).unwrap();
            crate::db::StableChunk { ordinal, sha256, compressed_bytes: 1 }
        })
        .collect::<Vec<_>>();
    let gate = hub.store.acquire_publication_gate().await.unwrap();
    let snapshot = Uuid::new_v4();
    let record = |count: usize| {
        hub.store
            .record_physical_v3_stable_chunks(&gate, hub.vehicle_id, snapshot, &chunks[..count], &[])
    };
    record(1771).expect("a full head");
    let refused = record(1772);
    assert!(matches!(refused, Err(crate::db::StoreError::LineageCatalogConflict)), "{refused:?}");
    let database = hub.store.open().unwrap();
    let recorded: i64 = database
        .query_row("SELECT COUNT(*) FROM physical_v3_stable_chunks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(recorded, 1771);
    let above = database.execute(
        "INSERT INTO physical_v3_stable_chunks(vehicle_id, snapshot_id, ordinal, sha256, compressed_bytes)
         VALUES (?1, ?2, 1771, ?3, 1)",
        rusqlite::params![hub.vehicle_id.to_string(), snapshot.to_string(), "0".repeat(64)],
    );
    assert!(above.is_err());
}

#[tokio::test]
async fn stable_chunk_limit_counts_roots_and_preserves_the_last_offer_on_overflow() {
    let _stable = StableChunksOn::new();
    // The limit of a product build, in the builder and in the catalogue.
    let limit = ProtocolLimits::hub_sync_v1_1_3_schema_2_2().max_chunks;
    assert_eq!(limit, 1771);
    assert_eq!(crate::db::MAX_STABLE_CHUNKS, limit);
    const { assert!(crate::db::MAX_PACK_OFFERS_PER_DEVICE >= 1771) };
    // The builder is held to 12 chunks here, so a few months cross it.
    TEST_STABLE_CHUNK_LIMIT.with(|cell| cell.set(Some(12)));
    let hub = hub();
    // One roots chunk, one update, and one drive chunk per UTC month.
    let history = History {
        months: 10,
        drives_per_month: 1,
        positions_per_month: 0,
        ..SMALL
    };
    let head = hub.publish("at-limit", history).await;
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::OK);
    let chunks = chunk_list(&serde_json::from_slice(&bytes_of(response).await).unwrap());
    assert_eq!(chunks.len(), 12);
    // A full head's manifest stays inside the control response limit.
    let manifest = bytes_of(hub.selected(STABLE).await).await;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let entry = serde_json::to_vec(&manifest["chunks"][11]).unwrap().len();
    assert!((entry + 16) * limit + 4096 < MAX_SYNC_CONTROL_RESPONSE_BYTES);
    let uri = format!(
        "/v1/vehicles/{}/sync/bundle?manifest_id={}",
        hub.vehicle_id, head.snapshot_id
    );
    let bundle = hub.get(&uri).await;
    assert_eq!(bundle.status(), StatusCode::OK);
    let frames = bundle_digests(&bundle_body(bundle).await);
    assert_eq!(
        frames,
        chunks
            .iter()
            .enumerate()
            .map(|(i, c)| (i as u32, c.0))
            .collect::<Vec<_>>()
    );

    let next = hub
        .publish(
            "over-limit",
            History {
                months: 11,
                ..history
            },
        )
        .await;
    assert_ne!(head.snapshot_id, next.snapshot_id);
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(bytes_of(response).await.is_empty());
    let fallback = hub.selected(hub_sync_v1::HUB_SYNC_PROFILE_14).await;
    assert_eq!(fallback.status(), StatusCode::OK);
    let raw = bytes_of(fallback).await;
    let signed = ManifestSigning::from_cursor_key(&hub.key)
        .signed_physical_manifest_document(&next)
        .unwrap();
    assert_eq!(raw, signed);
    for (digest, length) in chunk_list(&serde_json::from_slice(&raw).unwrap()) {
        let pack = hub.get(&pack_path(digest)).await;
        assert_eq!(pack.status(), StatusCode::OK);
        let body = bytes_of(pack).await;
        assert_eq!(
            (Sha256Digest::of_bytes(&body), body.len() as u64),
            (digest, length)
        );
    }
    // A failed candidate may share almost every object with the old head.
    // Its cleanup must leave the prior device's still leased objects alone.
    for &(digest, len) in [chunks.first().unwrap(), chunks.last().unwrap()] {
        let pack = hub.get(&pack_path(digest)).await;
        assert_eq!(pack.status(), StatusCode::OK);
        let body = bytes_of(pack).await;
        assert_eq!(
            (Sha256Digest::of_bytes(&body), body.len() as u64),
            (digest, len)
        );
    }
}

#[tokio::test]
async fn a_rebase_replaces_an_earlier_stable_choice_with_the_head_bound_one() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let first = hub.publish("first", SMALL).await;
    let head = hub.publish("second", History { extra_day: true, ..SMALL }).await;
    let bundle_uri = format!("/v1/vehicles/{}/sync/bundle?manifest_id={}", hub.vehicle_id, head.snapshot_id);
    // The device took the stable manifest of the head, then asks to resume
    // from the earlier head and is told to rebase onto the head-bound chunks.
    assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
    let request = Request::builder()
        .method("POST")
        .uri(format!("/v1/vehicles/{}/sync/changes-since", hub.vehicle_id))
        .header(header::AUTHORIZATION, format!("Bearer {}", hub.phone.bearer))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "base_receipt_id": first.receipt_id,
                "base_manifest_schema": "2.2",
                "from_sequence": first.head_sequence,
                "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
            }))
            .unwrap(),
        ))
        .unwrap();
    let response = hub.app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = String::from_utf8(bytes_of(response).await).unwrap();
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body.contains("rebase_required"), "{body}");
    // The bundle now follows the head-bound chunks the rebase delivered.
    let signing = ManifestSigning::from_cursor_key(&hub.key);
    let bound: serde_json::Value =
        serde_json::from_slice(&signing.signed_physical_manifest_document(&head).unwrap()).unwrap();
    let expected: Vec<_> = chunk_list(&bound).iter().enumerate().map(|(i, (d, _))| (i as u32, *d)).collect();
    let response = hub.get(&bundle_uri).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(bundle_digests(&bundle_body(response).await), expected);
}

/// The loopback router has no paired device to store a choice for. Its bundle
/// still follows the manifest it delivered last, and asks for one before that.
#[tokio::test]
async fn the_loopback_bundle_follows_the_manifest_it_delivered() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    let head = hub.publish("head", SMALL).await;
    let local = trusted_local_router(hub.store.clone(), false, Some(hub.key.clone()), None);
    let get = |uri: String, profile: Option<&str>| {
        let mut request = Request::builder().uri(uri);
        if let Some(profile) = profile {
            request = request
                .header(SYNC_PROFILE_HEADER, profile)
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2");
        }
        let (local, request) = (local.clone(), request.body(Body::empty()).unwrap());
        async move { local.oneshot(request).await.unwrap() }
    };
    let vehicle = format!("/v1/vehicles/{}/sync", hub.vehicle_id);
    let bundle_uri = format!("{vehicle}/bundle?manifest_id={}", head.snapshot_id);
    assert_eq!(get(bundle_uri.clone(), None).await.status(), StatusCode::NOT_FOUND);
    for profile in [hub_sync_v1::HUB_SYNC_PROFILE_14, STABLE, hub_sync_v1::HUB_SYNC_PROFILE_14] {
        let manifest = get(format!("{vehicle}/manifest"), Some(profile)).await;
        assert_eq!(manifest.status(), StatusCode::OK, "{profile}");
        let named = chunk_list(&serde_json::from_slice(&bytes_of(manifest).await).unwrap());
        let bundle = get(bundle_uri.clone(), None).await;
        assert_eq!(bundle.status(), StatusCode::OK, "{profile}");
        let expected: Vec<_> = named.iter().enumerate().map(|(i, (digest, _))| (i as u32, *digest)).collect();
        assert_eq!(bundle_digests(&bundle_body(bundle).await), expected, "{profile}");
    }
}

#[tokio::test]
async fn a_refused_1_8_request_hashes_no_stable_chunk() {
    let _stable = StableChunksOn::new();
    let hub = hub();
    hub.publish("head", SMALL).await;
    // The head has many chunks, so the 1.8 reader is refused on the count.
    assert_eq!(hub.selected(AMBIGUOUS).await.status(), StatusCode::NOT_ACCEPTABLE);
    assert!(hub.store.lineage_pack_hash_log().is_empty(), "refused before any hashing");
    // The 1.9 reader pays for the proof once, so the seam does record hashing.
    assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
    assert!(!hub.store.lineage_pack_hash_log().is_empty());
}


#[tokio::test]
async fn rotation_discards_only_unowned_delivery_objects() {
    let _stable = StableChunksOn::new();
    for offered in [false, true] {
        let hub = hub();
        let chunks = |id| {
            hub.store
                .physical_v3_stable_chunks(hub.vehicle_id, id)
                .unwrap()
                .unwrap()
                .into_iter()
                .map(|chunk| chunk.sha256)
                .collect::<Vec<_>>()
        };
        let object = |digest: Sha256Digest| {
            hub.store
                .packs_dir()
                .join("sha256")
                .join(format!("{digest}.sqlite.zst"))
        };
        let a = hub.publish("a", TINY).await;
        let stable_a = chunks(a.snapshot_id);
        if offered {
            assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
        }

        let revised = REVISED;
        let b = hub.publish("b", revised).await;
        let stable_b = chunks(b.snapshot_id);
        let old = stable_a
            .iter()
            .filter(|digest| !stable_b.contains(digest))
            .copied()
            .collect::<Vec<_>>();
        assert!(old.len() >= 2);
        let pinned = old[0];
        let db = hub.store.open().unwrap();
        db.execute(
            "INSERT INTO backup_pack_pins (pin_id,sha256,expires_at_ms) VALUES (?1,?2,?3)",
            rusqlite::params![Uuid::new_v4().to_string(), pinned.to_string(), i64::MAX],
        )
        .unwrap();
        drop(db);
        let delta = incoming_delta(&hub, &b, offered);
        assert!(delta.iter().all(|digest| object(*digest).is_file()));
        let c = hub
            .publish(
                "c",
                History {
                    revised_month: Some(0),
                    ..revised
                },
            )
            .await;
        let stable_c = chunks(c.snapshot_id);
        assert!(stable_c.iter().any(|digest| stable_a.contains(digest)));
        assert!(stable_c.iter().all(|digest| object(*digest).is_file()));
        for head in [&a, &b, &c] {
            assert!(
                head.manifest
                    .chunks
                    .iter()
                    .all(|chunk| object(chunk.sha256).is_file())
            );
        }
        assert!(object(pinned).is_file());
        for digest in &old[1..] {
            assert_eq!(
                object(*digest).exists(),
                offered,
                "superseded stable object"
            );
            if offered {
                assert_eq!(hub.get(&pack_path(*digest)).await.status(), StatusCode::OK);
            }
        }
        for digest in delta {
            assert_eq!(object(digest).exists(), offered, "superseded delta");
            if offered {
                assert_eq!(hub.get(&pack_path(digest)).await.status(), StatusCode::OK);
            }
        }
        assert_eq!(hub.selected(STABLE).await.status(), StatusCode::OK);
        assert_eq!(
            hub.store
                .storage_census()
                .unwrap()
                .orphans
                .reclaimable_files,
            0
        );
    }
}

const REVISED: History = History {
    extra_day: true,
    ..TINY
};
const NEXT: History = History {
    revised_month: Some(0),
    ..REVISED
};

fn incoming_delta(
    hub: &Hub,
    b: &crate::db::PendingPhysicalV3Admission,
    offered: bool,
) -> Vec<Sha256Digest> {
    let db = hub.store.open().unwrap();
    let delta = db
        .prepare("SELECT sha256 FROM physical_v3_delta_packs WHERE target_receipt_id=?1")
        .unwrap()
        .query_map([&b.receipt_id], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|row| row.unwrap().parse::<Sha256Digest>().unwrap())
        .collect::<Vec<_>>();
    assert!(!delta.is_empty());
    drop(db);

    if offered {
        let offers = delta
            .iter()
            .map(|&digest| crate::db::PackOffer {
                digest,
                kind: crate::db::PackOfferKind::Delta,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            hub.store
                .record_pack_offers_at(
                    hub.phone.device_id,
                    hub.vehicle_id,
                    &b.receipt_id,
                    &offers,
                    current_epoch_ms().unwrap(),
                )
                .unwrap(),
            crate::db::PackOfferRecord::Recorded
        );
    }
    delta
}

/// Heads `a` then `b` with `b`'s incoming delta offered to the phone.
/// Returns `b`, its stable chunks and its delta objects.
async fn offered_rotation(
    hub: &Hub,
) -> (
    crate::db::PendingPhysicalV3Admission,
    Vec<Sha256Digest>,
    Vec<Sha256Digest>,
) {
    hub.publish("a", TINY).await;
    let b = hub.publish("b", REVISED).await;
    let stable = hub
        .store
        .physical_v3_stable_chunks(hub.vehicle_id, b.snapshot_id)
        .unwrap()
        .unwrap();
    let stable = stable
        .into_iter()
        .map(|chunk| chunk.sha256)
        .collect::<Vec<_>>();
    assert!(!stable.is_empty());
    let delta = incoming_delta(hub, &b, true);
    (b, stable, delta)
}

/// The current manifest names this head. Each downloaded object matches its digest.
async fn assert_serving(
    hub: &Hub,
    head: &crate::db::PendingPhysicalV3Admission,
    objects: &[Sha256Digest],
) {
    let response = hub.selected(STABLE).await;
    assert_eq!(response.status(), StatusCode::OK);
    let manifest: serde_json::Value = serde_json::from_slice(&bytes_of(response).await).unwrap();
    assert_eq!(manifest["manifest_id"], head.snapshot_id.to_string());
    assert_eq!(manifest["receipt_id"], head.receipt_id);
    let current = hub
        .store
        .pending_physical_v3_admission_for_vehicle(hub.vehicle_id)
        .unwrap()
        .unwrap();
    assert_eq!(current.receipt_id, head.receipt_id);
    for digest in objects {
        let response = hub.get(&pack_path(*digest)).await;
        assert_eq!(response.status(), StatusCode::OK, "{digest}");
        assert_eq!(Sha256Digest::of_bytes(&bytes_of(response).await), *digest);
    }
}

async fn rotate_to_next(
    hub: &Hub,
    name: &str,
) -> Result<PhysicalV3Publication, SourceDbPhysicalPublicationError> {
    let stage = history_stage(hub.temp.path(), name, NEXT);
    publish_sealed_physical_v3_stage(&hub.store, &hub.key, hub.binding.clone(), stage).await
}

/// The phone can finish its earlier download after the new head goes public.
async fn assert_rotated(
    hub: &Hub,
    c: &PhysicalV3Publication,
    b: &crate::db::PendingPhysicalV3Admission,
    delta: &[Sha256Digest],
) {
    assert_eq!(c.kind, PhysicalV3PublicationKind::Rotation);
    assert_eq!(c.admission.head_sequence, b.head_sequence + 1);
    let stable = hub
        .store
        .physical_v3_stable_chunks(hub.vehicle_id, c.admission.snapshot_id)
        .unwrap()
        .unwrap();
    let served = stable
        .iter()
        .map(|chunk| chunk.sha256)
        .chain(delta.iter().copied())
        .collect::<Vec<_>>();
    assert_serving(hub, &c.admission, &served).await;
}

#[tokio::test]
async fn a_refused_rotation_keeps_the_current_head_and_a_retry_succeeds() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};
    let _stable = StableChunksOn::new();
    let hub = hub();
    let (b, stable, delta) = offered_rotation(&hub).await;
    let served = [stable, delta.clone()].concat();
    assert_serving(&hub, &b, &served).await;

    // The refusal comes after the stable sidecar and delta were written.
    let fault = inject(DurabilityFaultPoint::CatalogueBeforeCommit);
    let refused = rotate_to_next(&hub, "refused").await;
    drop(fault);
    assert!(
        matches!(
            refused,
            Err(SourceDbPhysicalPublicationError::Store(
                crate::db::StoreError::CatalogueDurability(_)
            ))
        ),
        "{refused:?}"
    );
    assert_serving(&hub, &b, &served).await;
    for chunk in &b.manifest.chunks {
        let object = hub
            .store
            .packs_dir()
            .join("sha256")
            .join(format!("{}.sqlite.zst", chunk.sha256));
        assert!(object.is_file(), "head-bound object of the retained head");
    }

    // Retrying the sealed source succeeds without advancing its clock.
    let c = rotate_to_next(&hub, "retry")
        .await
        .expect("retry publishes");
    assert_rotated(&hub, &c, &b, &delta).await;
}

#[tokio::test]
async fn a_failure_after_the_rotation_commit_is_still_a_confirmed_publication() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};
    let _stable = StableChunksOn::new();
    let hub = hub();
    let (b, _, delta) = offered_rotation(&hub).await;
    let fault = inject(DurabilityFaultPoint::CatalogueAfterCommit);
    let published = rotate_to_next(&hub, "committed").await;
    drop(fault);
    let c = published.expect("a committed rotation must not report failure");
    assert_rotated(&hub, &c, &b, &delta).await;
    // Repeating the stage finds the public head instead of rotating again.
    let again = rotate_to_next(&hub, "again")
        .await
        .expect("idempotent retry");
    assert_eq!(again.admission.receipt_id, c.admission.receipt_id);
}
