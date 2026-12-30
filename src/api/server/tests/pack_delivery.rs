// SPDX-License-Identifier: AGPL-3.0-only

//! Pack delivery fixtures and measurements for the first-sync path: a
//! many-chunk physical head of synthetic packs served through the paired
//! router. Run the ignored measurements with an optimised test profile:
//! `cargo test --config profile.test.opt-level=2 --lib pack_delivery_measure -- --ignored --nocapture`.

use super::*;
use crate::{
    hub_pack::ProjectionPackWriter,
    source_db_projection::SourceDbUpdatePhysicalV2_2,
    source_db_stage::{SourceDbStage, SourceDbStageLimits, SourceDbStageTable},
    sync::physical_fragments::{
        SourceDbPhysicalFragmentLimits, tests::seed_roots,
        write_staged_physical_updates_snapshot_v3_with_limits,
    },
};

pub(super) struct BulkHead {
    pub(super) store: HubStore,
    pub(super) key: CursorKey,
    pub(super) vehicle_id: Uuid,
    pub(super) manifest_id: Uuid,
    pub(super) digests: Vec<Sha256Digest>,
    pub(super) _temp: tempfile::TempDir,
}

/// Deterministic incompressible text for an update's `version`.
fn noise_hex(seed: u64) -> String {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut text = String::with_capacity(32);
    for _ in 0..2 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        text.push_str(&format!("{state:016x}"));
    }
    text
}

/// A public physical head of `chunks` packs of `rows_per_chunk` update rows
/// each. Seven thousand rows make a pack of about 150 kB, as a real history's.
pub(super) fn bulk_head(chunks: u32, rows_per_chunk: u32) -> BulkHead {
    let updates = chunks * rows_per_chunk;
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x5b; 32]);
    let source = store
        .register_source(
            &SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "bulk-head"),
            1_000,
        )
        .expect("source");
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "1"), 1_000)
        .expect("vehicle");
    let binding = store
        .v2_projection_binding(vehicle.vehicle_id)
        .expect("binding");
    let mut stage = SourceDbStage::create_physical_v3(
        temp.path().join("stage"),
        SourceDbStageLimits {
            max_rows: u64::from(updates) + 3,
            max_stage_bytes: 4 * 1024 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("stage");
    seed_roots(&mut stage);
    // One page is one durable write; a write for each row is slow.
    let ids: Vec<i32> = (10..10 + i32::try_from(updates).expect("update count")).collect();
    for page in ids.chunks(10_000) {
        let rows = page.iter().map(|&id| {
            let update = SourceDbUpdatePhysicalV2_2 {
                id,
                car_id: 1,
                start_date_pg_us: i64::from(id) * 1_000_000,
                end_date_pg_us: None,
                version: Some(noise_hex(u64::try_from(id).expect("id"))),
            };
            (i64::from(id), update)
        });
        stage
            .insert_page(SourceDbStageTable::Updates, rows)
            .expect("updates");
    }
    stage.seal().expect("sealed stage");
    let candidate = write_staged_physical_updates_snapshot_v3_with_limits(
        &stage,
        &ProjectionPackWriter::new(store.packs_dir()),
        binding,
        Uuid::new_v4(),
        SequenceRange { from_exclusive: 7, to_inclusive: 7 },
        &key,
        SourceDbPhysicalFragmentLimits {
            max_rows_per_chunk: u64::from(rows_per_chunk) + 3,
            max_projected_json_bytes: 8 * 1024 * 1024,
        },
    )
    .expect("candidate");
    assert_eq!(candidate.chunks.len(), chunks as usize, "one chunk per {rows_per_chunk} rows");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let admission = store
        .stage_pending_physical_v3_admission(&gate, candidate)
        .expect("admission");
    drop(gate);
    BulkHead {
        vehicle_id: admission.vehicle_id,
        manifest_id: admission.snapshot_id,
        digests: admission.manifest.chunks.iter().map(|chunk| chunk.sha256).collect(),
        store,
        key,
        _temp: temp,
    }
}

pub(super) struct Phone {
    pub(super) device_id: Uuid,
    pub(super) bearer: String,
}

pub(super) fn pair_phone(store: &HubStore, name: &str) -> Phone {
    let now = current_epoch_ms().expect("clock");
    let invitation = store.create_pairing(name, now - 1, i64::MAX).expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), name, now)
        .expect("paired access");
    Phone {
        device_id: access.device_id,
        bearer: access.access_token.as_bearer().to_owned(),
    }
}

pub(super) fn authorised_get(uri: &str, bearer: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .body(Body::empty())
        .unwrap()
}

pub(super) fn pack_path(digest: Sha256Digest) -> String {
    format!("/v1/packs/sha256/{digest}.sqlite.zst")
}

/// CPU seconds this process has used (Linux; zero elsewhere).
fn cpu_seconds() -> f64 {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let used = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
        used.tv_sec as f64 + used.tv_nsec as f64 / 1e9
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        0.0
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * fraction).round() as usize]
}

/// Per-pack cost at the handler: one stream, then four devices times two
/// streams (the Hub's global cap), through the router with no network.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run in release with --nocapture"]
async fn pack_delivery_measure_per_pack() {
    let chunks: u32 = std::env::var("FFS_CHUNKS").ok().and_then(|v| v.parse().ok()).unwrap_or(1112);
    let rows: u32 = std::env::var("FFS_ROWS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let build = std::time::Instant::now();
    let head = bulk_head(chunks, rows);
    let total: u64 = head
        .digests
        .iter()
        .map(|digest| std::fs::metadata(head.store.packs_dir().join("sha256").join(format!("{digest}.sqlite.zst"))).unwrap().len())
        .sum();
    eprintln!("fixture: {} packs, {} bytes, built in {:.1}s", head.digests.len(), total, build.elapsed().as_secs_f64());
    let app = paired_router(head.store.clone(), &head.key);
    let phones: Vec<Phone> = (0..4).map(|n| pair_phone(&head.store, &format!("phone {n}"))).collect();

    // One stream: CPU seconds per pack over the whole process.
    let sample = 200.min(head.digests.len());
    let cpu_before = cpu_seconds();
    let wall = std::time::Instant::now();
    let mut single_bytes = 0_usize;
    for digest in &head.digests[..sample] {
        let response = app.clone().oneshot(authorised_get(&pack_path(*digest), &phones[0].bearer)).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        single_bytes += body_len(response).await;
    }
    let wall_s = wall.elapsed().as_secs_f64();
    let cpu_s = cpu_before_delta(cpu_before);
    eprintln!(
        "single stream: {sample} packs, {:.1} ms wall/pack, {:.1} ms cpu/pack, {:.1} MB/s",
        wall_s * 1e3 / sample as f64,
        cpu_s * 1e3 / sample as f64,
        single_bytes as f64 / 1e6 / wall_s
    );

    // Eight streams: four devices times two.
    let queue = std::sync::Arc::new(std::sync::Mutex::new(head.digests.iter().copied().collect::<std::collections::VecDeque<_>>()));
    let wall = std::time::Instant::now();
    let cpu_before = cpu_seconds();
    let mut workers = Vec::new();
    for phone in &phones {
        for _ in 0..2 {
            let (app, queue, bearer) = (app.clone(), queue.clone(), phone.bearer.clone());
            workers.push(tokio::spawn(async move {
                let mut ttfb = Vec::new();
                let mut bytes = 0_usize;
                let mut refused = 0_usize;
                loop {
                    let Some(digest) = queue.lock().unwrap().pop_front() else { break };
                    let started = std::time::Instant::now();
                    let response = app.clone().oneshot(authorised_get(&pack_path(digest), &bearer)).await.unwrap();
                    let first = started.elapsed().as_secs_f64();
                    if response.status() != StatusCode::OK {
                        refused += 1;
                        queue.lock().unwrap().push_back(digest);
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                    ttfb.push(first);
                    bytes += body_len(response).await;
                }
                (ttfb, bytes, refused)
            }));
        }
    }
    let mut ttfb = Vec::new();
    let (mut bytes, mut refused) = (0, 0);
    for worker in workers {
        let (t, b, r) = worker.await.unwrap();
        ttfb.extend(t);
        bytes += b;
        refused += r;
    }
    let wall_s = wall.elapsed().as_secs_f64();
    let cpu_s = cpu_before_delta(cpu_before);
    ttfb.sort_by(f64::total_cmp);
    eprintln!(
        "8 streams: {} packs, {:.2} MB/s, {:.1} ms cpu/pack, handler TTFB p50 {:.1} ms p90 {:.1} ms max {:.1} ms, {refused} refused",
        ttfb.len(),
        bytes as f64 / 1e6 / wall_s,
        cpu_s * 1e3 / ttfb.len() as f64,
        percentile(&ttfb, 0.5) * 1e3,
        percentile(&ttfb, 0.9) * 1e3,
        percentile(&ttfb, 1.0) * 1e3,
    );
}

fn cpu_before_delta(before: f64) -> f64 {
    cpu_seconds() - before
}

async fn body_len(response: Response) -> usize {
    body(response).await.len()
}

pub(super) async fn body(response: Response) -> Vec<u8> {
    // Copy each frame as it arrives, like a writer that has consumed it.
    // collect() would retain every frame permit until the end of the body.
    let (bytes, failed) = drain_until_error(response).await;
    assert!(!failed, "body delivery failed");
    bytes
}

/// Where one pack request spends its time: each catalogue call of the pack
/// handler, timed on its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "measurement; run in release with --nocapture"]
async fn pack_delivery_measure_lookups() {
    let chunks: u32 = std::env::var("FFS_CHUNKS").ok().and_then(|v| v.parse().ok()).unwrap_or(1112);
    let head = bulk_head(chunks, 1);
    let phone = pair_phone(&head.store, "phone");
    let scope = crate::db::VehicleScope::Device(phone.device_id);
    let digest = head.digests[head.digests.len() / 2];
    let time = |label: &str, mut call: Box<dyn FnMut()>| {
        call();
        let started = std::time::Instant::now();
        for _ in 0..50 {
            call();
        }
        eprintln!("{label}: {:.3} ms", started.elapsed().as_secs_f64() * 1e3 / 50.0);
    };
    let store = head.store.clone();
    time("authenticate_device", Box::new({ let (s, b) = (store.clone(), phone.bearer.clone()); move || { s.authenticate_device(&b).unwrap().unwrap(); } }));
    time("vehicle_accessible", Box::new({ let (s, v) = (store.clone(), head.vehicle_id); move || { s.vehicle_accessible(scope, v, VehicleVisibility::Active).unwrap(); } }));
    time("pack_for_digest_in_scope (miss)", Box::new({ let s = store.clone(); move || { s.pack_for_digest_in_scope(digest, scope).unwrap(); } }));
    time("pending_physical_v3_pack_for_digest", Box::new({ let s = store.clone(); move || { s.pending_physical_v3_pack_for_digest(digest, scope).unwrap().unwrap(); } }));
    time("pending_physical_v3_control_admission_for_vehicle", Box::new({ let (s, v) = (store.clone(), head.vehicle_id); move || { s.pending_physical_v3_control_admission_for_vehicle(v).unwrap().unwrap(); } }));
    let path = store.packs_dir().join("sha256").join(format!("{digest}.sqlite.zst"));
    time("read + sha256 of one pack", Box::new({ let p = path.clone(); move || { let bytes = std::fs::read(&p).unwrap(); let _ = Sha256Digest::of_bytes(&bytes); } }));
}

// ---- the bundle route -------------------------------------------------------

/// One parsed frame: chunk index, digest and pack bytes.
type Frame = (u32, [u8; 32], Vec<u8>);

fn parse_frames(mut bytes: &[u8]) -> Vec<Frame> {
    let mut frames = Vec::new();
    while !bytes.is_empty() {
        assert!(bytes.len() >= 44, "a frame header is 44 bytes");
        let index = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
        let length = usize::try_from(u64::from_be_bytes(bytes[4..12].try_into().unwrap())).unwrap();
        let digest: [u8; 32] = bytes[12..44].try_into().unwrap();
        assert!(bytes.len() >= 44 + length, "a frame carries its whole pack");
        frames.push((index, digest, bytes[44..44 + length].to_vec()));
        bytes = &bytes[44 + length..];
    }
    frames
}

fn bundle_uri(vehicle: Uuid, manifest: impl std::fmt::Display, from: Option<&str>) -> String {
    match from {
        Some(from) => format!("/v1/vehicles/{vehicle}/sync/bundle?manifest_id={manifest}&from_chunk={from}"),
        None => format!("/v1/vehicles/{vehicle}/sync/bundle?manifest_id={manifest}"),
    }
}

async fn bundle_status(app: &Router, vehicle: Uuid, manifest: Uuid, bearer: &str) -> StatusCode {
    status_of(app, &bundle_uri(vehicle, manifest, None), bearer).await
}

async fn status_of(app: &Router, uri: &str, bearer: &str) -> StatusCode {
    app.clone().oneshot(authorised_get(uri, bearer)).await.unwrap().status()
}

#[tokio::test]
async fn bundle_frames_are_the_per_digest_objects_in_chunk_order() {
    let head = bulk_head(6, 1);
    let app = paired_router(head.store.clone(), &head.key);
    let phone = pair_phone(&head.store, "phone");
    let response = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, head.manifest_id, None), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/vnd.teslatlas.sync-pack-bundle;version=1"
    );
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let declared: usize = response.headers()[header::CONTENT_LENGTH].to_str().unwrap().parse().unwrap();
    let bytes = body(response).await;
    assert_eq!(bytes.len(), declared, "Content-Length is the exact body size");
    let frames = parse_frames(&bytes);
    assert_eq!(frames.len(), head.digests.len());
    for (position, (index, digest, pack)) in frames.iter().enumerate() {
        assert_eq!(*index as usize, position);
        assert_eq!(digest, head.digests[position].as_bytes());
        assert_eq!(Sha256Digest::of_bytes(pack).as_bytes(), digest);
        let single = app
            .clone()
            .oneshot(authorised_get(&pack_path(head.digests[position]), &phone.bearer))
            .await
            .unwrap();
        assert_eq!(single.status(), StatusCode::OK);
        assert_eq!(&body(single).await, pack, "frame {position} equals the per-digest object");
    }
}

#[tokio::test]
async fn bundle_resumes_from_a_chunk_and_refuses_bad_queries() {
    let head = bulk_head(6, 1);
    let app = paired_router(head.store.clone(), &head.key);
    let phone = pair_phone(&head.store, "phone");
    let get = |from: Option<&str>| {
        let (app, uri, bearer) = (app.clone(), bundle_uri(head.vehicle_id, head.manifest_id, from), phone.bearer.clone());
        async move { app.oneshot(authorised_get(&uri, &bearer)).await.unwrap() }
    };
    let full = parse_frames(&body(get(None).await).await);
    let tail = get(Some("4")).await;
    assert_eq!(tail.status(), StatusCode::OK);
    let tail = parse_frames(&body(tail).await);
    assert_eq!(tail.iter().map(|frame| frame.0).collect::<Vec<_>>(), [4, 5]);
    assert_eq!(tail[..], full[4..], "a resumed bundle is the tail of the whole one");
    // Everything held: an empty, successful bundle.
    let done = get(Some("6")).await;
    assert_eq!(done.status(), StatusCode::OK);
    assert_eq!(done.headers()[header::CONTENT_LENGTH], "0");
    assert!(body(done).await.is_empty());
    for bad in ["7", "99999999999", "-1", "+1", "", "0x1", "1.5"] {
        assert_eq!(get(Some(bad)).await.status(), StatusCode::BAD_REQUEST, "from_chunk={bad:?}");
    }
    let base = format!("/v1/vehicles/{}/sync/bundle", head.vehicle_id);
    for uri in [
        base.clone(),
        format!("{base}?from_chunk=1"),
        format!("{base}?manifest_id=not-a-uuid"),
        format!("{base}?manifest_id={0}&manifest_id={0}", head.manifest_id),
        format!("{base}?manifest_id={}&from_chunk=1&from_chunk=2", head.manifest_id),
        format!("{base}?manifest_id={}&extra=1", head.manifest_id),
    ] {
        assert_eq!(status_of(&app, &uri, &phone.bearer).await, StatusCode::BAD_REQUEST, "{uri}");
    }
}

#[tokio::test]
async fn bundle_of_an_unknown_ungranted_or_unauthorised_request_is_not_served() {
    let head = bulk_head(3, 1);
    // A second vehicle with its own head, granted to a second device only.
    let other = {
        let gate = head.store.try_acquire_publication_gate().expect("gate");
        let (binding, candidate) =
            crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source(
                &head._temp.path().join("other"), &head.store, &head.key, 2, "other-vehicle");
        let admission = head.store.stage_pending_physical_v3_admission(&gate, candidate).expect("other head");
        (binding.vehicle_id, admission.snapshot_id)
    };
    let app = paired_router(head.store.clone(), &head.key);
    let phone = pair_phone(&head.store, "phone");
    let now = current_epoch_ms().expect("clock");
    let invitation = head
        .store
        .create_pairing_with_scope("only other", now - 1, i64::MAX, &crate::db::PairingScope::Vehicles(vec![other.0]))
        .expect("invitation");
    let narrow = head
        .store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "narrow", now)
        .expect("claim")
        .access_token
        .as_bearer()
        .to_owned();
    assert_eq!(bundle_status(&app, head.vehicle_id, head.manifest_id, &phone.bearer).await, StatusCode::OK);
    // A manifest that is not the vehicle's head, and one of another vehicle.
    assert_eq!(bundle_status(&app, head.vehicle_id, Uuid::new_v4(), &phone.bearer).await, StatusCode::NOT_FOUND);
    assert_eq!(bundle_status(&app, head.vehicle_id, other.1, &phone.bearer).await, StatusCode::NOT_FOUND);
    // A device not granted the vehicle is told what an unknown vehicle is told.
    let ungranted = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, head.manifest_id, None), &narrow))
        .await
        .unwrap();
    let unknown = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(Uuid::new_v4(), head.manifest_id, None), &narrow))
        .await
        .unwrap();
    assert_eq!(ungranted.status(), StatusCode::NOT_FOUND);
    assert_eq!(ungranted.status(), unknown.status());
    assert_eq!(body(ungranted).await, body(unknown).await);
    assert_eq!(bundle_status(&app, other.0, other.1, &narrow).await, StatusCode::OK);
    // No bearer, a wrong bearer.
    let bare = Request::builder()
        .uri(bundle_uri(head.vehicle_id, head.manifest_id, None))
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(bare).await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(bundle_status(&app, head.vehicle_id, head.manifest_id, "not-a-bearer").await, StatusCode::UNAUTHORIZED);
    // A de-grant applies to the next request.
    head.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM device_vehicle_grants WHERE device_id = ?1 AND vehicle_id = ?2",
            [phone.device_id.to_string(), head.vehicle_id.to_string()],
        )
        .unwrap();
    assert_eq!(bundle_status(&app, head.vehicle_id, head.manifest_id, &phone.bearer).await, StatusCode::NOT_FOUND);
}

fn paired_app_state(head: &BulkHead) -> AppState {
    AppState::new(
        head.store.clone(),
        false,
        true,
        true,
        Some(ManifestSigning::from_cursor_key(&head.key)),
        Some(head.key.clone()),
        None,
    )
}

#[tokio::test]
async fn a_bundle_holds_exactly_one_stream_slot_until_it_ends() {
    // More frames than the producer reads ahead, so an unread bundle stays open.
    let head = bulk_head(12, 1);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phones: Vec<Phone> = (0..5).map(|n| pair_phone(&head.store, &format!("phone {n}"))).collect();
    let open = |phone: &Phone| {
        let (app, uri, bearer) = (app.clone(), bundle_uri(head.vehicle_id, head.manifest_id, None), phone.bearer.clone());
        async move { app.oneshot(authorised_get(&uri, &bearer)).await.unwrap() }
    };
    let slots = || state.pack_stream_slots.available_permits();
    assert_eq!(slots(), MAX_ACTIVE_PACK_STREAMS);

    let first = open(&phones[0]).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(slots(), MAX_ACTIVE_PACK_STREAMS - 1, "one slot for the whole bundle, not one per pack");
    assert_eq!(state.pack_streams_by_device.lock().unwrap()[&phones[0].device_id], 1);
    let second = open(&phones[0]).await;
    assert_eq!(second.status(), StatusCode::OK);
    // The device's own cap is two streams, bundles and packs together.
    let refused = open(&phones[0]).await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused.headers()[header::RETRY_AFTER], "1");
    let single = app
        .clone()
        .oneshot(authorised_get(&pack_path(head.digests[0]), &phones[0].bearer))
        .await
        .unwrap();
    assert_eq!(single.status(), StatusCode::SERVICE_UNAVAILABLE);

    // HEAD names the size and takes no slot.
    let head_request = Request::builder()
        .method("HEAD")
        .uri(bundle_uri(head.vehicle_id, head.manifest_id, None))
        .header(header::AUTHORIZATION, format!("Bearer {}", phones[0].bearer))
        .body(Body::empty())
        .unwrap();
    let head_response = app.clone().oneshot(head_request).await.unwrap();
    assert_eq!(head_response.status(), StatusCode::OK);
    assert!(head_response.headers().contains_key(header::CONTENT_LENGTH));
    assert_eq!(slots(), MAX_ACTIVE_PACK_STREAMS - 2);

    // The global cap is eight: three more devices take two each, the fifth is refused.
    let mut held = vec![first, second];
    for phone in &phones[1..4] {
        held.push(open(phone).await);
        held.push(open(phone).await);
    }
    assert!(held.iter().all(|response| response.status() == StatusCode::OK));
    assert_eq!(slots(), 0);
    assert_eq!(open(&phones[4]).await.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Dropping a response frees its slot; draining one to its end does too.
    drop(held.remove(0));
    let drained = held.remove(0);
    assert_eq!(parse_frames(&body(drained).await).len(), head.digests.len());
    for _ in 0..200 {
        if slots() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(slots(), 2);
    assert!(!state.pack_streams_by_device.lock().unwrap().contains_key(&phones[0].device_id));
    drop(held);
    for _ in 0..200 {
        if slots() == MAX_ACTIVE_PACK_STREAMS {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(slots(), MAX_ACTIVE_PACK_STREAMS);
    assert!(state.pack_streams_by_device.lock().unwrap().is_empty());
}

async fn assert_bundle_slots_released(state: &AppState) {
    let all = u32::try_from(MAX_ACTIVE_PACK_STREAMS).unwrap();
    let _permits = tokio::time::timeout(
        Duration::from_secs(2),
        state.pack_stream_slots.acquire_many(all),
    )
    .await
    .expect("bundle producer stopped")
    .unwrap();
    assert!(state.pack_streams_by_device.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_slow_bundle_writer_holds_at_most_the_frame_budget() {
    let head = bulk_head(12, 1);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let uri = bundle_uri(head.vehicle_id, head.manifest_id, None);
    let mut body = app.oneshot(authorised_get(&uri, &phone.bearer)).await.unwrap().into_body();
    let mut pending = Vec::new();
    for _ in 0..pack_bundle::BUNDLE_FRAMES_IN_FLIGHT {
        let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
        // Even an unwritten tail keeps its whole allocation alive.
        pending.push(frame.slice(1..));
    }
    assert!(tokio::time::timeout(Duration::from_millis(50), body.frame()).await.is_err());
    let reads = || state.pack_cache.hashed.load(Ordering::SeqCst);
    assert_eq!(reads(), pending.len(), "no extra pack read behind a full window");
    pending.pop();
    let next = body.frame().await.unwrap().unwrap();
    assert_eq!(reads(), pack_bundle::BUNDLE_FRAMES_IN_FLIGHT + 1);
    drop(body);
    drop(pending);
    assert_eq!(state.pack_stream_slots.available_permits(), MAX_ACTIVE_PACK_STREAMS - 1);
    assert_eq!(state.pack_streams_by_device.lock().unwrap()[&phone.device_id], 1);
    drop(next);
    assert_bundle_slots_released(&state).await;
}

#[tokio::test]
async fn a_disconnect_during_the_last_bundle_write_frees_both_slots() {
    use hyper_util::{rt::TokioIo, service::TowerToHyperService};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let head = bulk_head(1, 1_000);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let uri = bundle_uri(head.vehicle_id, head.manifest_id, None);
    let (mut client, io) = tokio::io::duplex(512);
    let mut server = configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
    let connection = server.http_builder().serve_connection_with_upgrades(
        TokioIo::new(io),
        TowerToHyperService::new(app),
    );
    let disconnect = async move {
        let request = format!(
            "GET {uri} HTTP/1.1\r\nHost: fixture\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
            phone.bearer
        );
        client.write_all(request.as_bytes()).await.unwrap();
        // The only frame has left the producer but cannot fit in the pipe.
        let mut prefix = [0; 1024];
        client.read_exact(&mut prefix).await.unwrap();
        assert!(prefix.starts_with(b"HTTP/1.1 200 OK"));
        assert_eq!(state.pack_stream_slots.available_permits(), MAX_ACTIVE_PACK_STREAMS - 1);
        assert_eq!(state.pack_streams_by_device.lock().unwrap()[&phone.device_id], 1);
        drop(client);
        assert_bundle_slots_released(&state).await;
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        let (served, ()) = tokio::join!(connection, disconnect);
        assert!(served.is_err(), "the write was interrupted");
    })
    .await
    .expect("disconnect closes the connection");
}

#[tokio::test]
async fn a_stalled_http_reader_releases_both_bundle_slots_by_the_idle_deadline() {
    exercise_bundle_reader(false).await;
}

#[tokio::test]
async fn a_slow_http_reader_can_take_longer_than_the_idle_deadline_per_frame() {
    exercise_bundle_reader(true).await;
}

async fn exercise_bundle_reader(keep_reading: bool) {
    use axum_server::accept::Accept;
    use hyper_util::{rt::TokioIo, service::TowerToHyperService};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let head = bulk_head(12, 200);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let uri = bundle_uri(head.vehicle_id, head.manifest_id, None);
    let (mut client, io) = tokio::io::duplex(512);
    let mut server = configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
    // Keep hyper's write buffer smaller than the frame window so even this
    // small fixture blocks the writer before it can poll the body to EOF.
    server.http_builder().http1().max_buf_size(8192);
    let (io, app) = server.get_ref().accept(io, app).await.unwrap();
    let connection = server.http_builder().serve_connection_with_upgrades(
        TokioIo::new(io),
        TowerToHyperService::new(app),
    );
    let reader = async {
        let request = format!(
            "GET {uri} HTTP/1.1\r\nHost: fixture\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
            phone.bearer
        );
        client.write_all(request.as_bytes()).await.unwrap();
        let mut response = vec![0; 256];
        client.read_exact(&mut response).await.unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK"));
        while state.pack_cache.hashed.load(Ordering::SeqCst) < pack_bundle::BUNDLE_FRAMES_IN_FLIGHT {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(state.pack_stream_slots.available_permits(), MAX_ACTIVE_PACK_STREAMS - 1);
        assert_eq!(state.pack_streams_by_device.lock().unwrap()[&phone.device_id], 1);
        tokio::time::pause();
        if keep_reading {
            // Drain part of the first frame over 1.5 idle intervals. No
            // frame permit is returned yet, but every read allows a write.
            for _ in 0..3 {
                tokio::time::sleep(PACK_STREAM_IDLE_TIMEOUT / 2).await;
                let mut part = [0; 512];
                client.read_exact(&mut part).await.unwrap();
                response.extend_from_slice(&part);
            }
            tokio::time::resume();
            client.read_to_end(&mut response).await.unwrap();
            let start = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let frames = parse_frames(&response[start..]);
            assert_eq!(frames.len(), head.digests.len());
            for ((_, _, bytes), digest) in frames.iter().zip(&head.digests) {
                assert_eq!(Sha256Digest::of_bytes(bytes), *digest);
            }
        } else {
            // Leave the peer open. Only the server can break the stall.
            tokio::time::sleep(PACK_STREAM_IDLE_TIMEOUT + Duration::from_millis(100)).await;
            assert_eq!(state.pack_stream_slots.available_permits(), MAX_ACTIVE_PACK_STREAMS);
            assert!(state.pack_streams_by_device.lock().unwrap().is_empty());
        }
    };
    let (served, ()) = tokio::time::timeout(PACK_STREAM_IDLE_TIMEOUT * 2, async {
        tokio::join!(connection, reader)
    })
    .await
    .expect("bounded bundle exchange");
    assert_eq!(served.is_ok(), keep_reading);
    assert_bundle_slots_released(&state).await;
}

fn pack_file(head: &BulkHead, digest: Sha256Digest) -> std::path::PathBuf {
    head.store.packs_dir().join("sha256").join(format!("{digest}.sqlite.zst"))
}

/// Everything a body delivers before it fails, and whether it failed.
async fn drain_until_error(response: Response) -> (Vec<u8>, bool) {
    let mut body = response.into_body();
    let mut received = Vec::new();
    loop {
        match body.frame().await {
            None => return (received, false),
            Some(Ok(frame)) => {
                if let Some(data) = frame.data_ref() {
                    received.extend_from_slice(data);
                }
            }
            Some(Err(_)) => return (received, true),
        }
    }
}

#[tokio::test]
async fn a_damaged_pack_ends_the_bundle_after_the_frames_before_it() {
    let head = bulk_head(6, 1);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let path = pack_file(&head, head.digests[3]);
    let mut bytes = fs::read(&path).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o644);
    fs::set_permissions(&path, permissions).unwrap();
    bytes[0] ^= 0xff;
    fs::write(&path, &bytes).unwrap();
    let response = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, head.manifest_id, None), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "the catalogue pass cannot see a same-size damaged file");
    let declared: usize = response.headers()[header::CONTENT_LENGTH].to_str().unwrap().parse().unwrap();
    let (received, failed) = drain_until_error(response).await;
    assert!(failed, "the body ends in an error, never as a shorter success");
    assert!(received.len() < declared);
    let frames = parse_frames(&received);
    assert_eq!(frames.iter().map(|frame| frame.0).collect::<Vec<_>>(), [0, 1, 2]);
    for (index, digest, pack) in &frames {
        assert_eq!(digest, head.digests[*index as usize].as_bytes());
        assert_eq!(Sha256Digest::of_bytes(pack).as_bytes(), digest);
    }
    // The client resumes after what it holds and meets the same refusal there.
    let resumed = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, head.manifest_id, Some("3")), &phone.bearer))
        .await
        .unwrap();
    let (received, failed) = drain_until_error(resumed).await;
    assert!(failed && received.is_empty());
    assert_bundle_slots_released(&state).await;
}

#[tokio::test]
async fn a_grant_removed_mid_bundle_stops_the_delivery() {
    let head = bulk_head(40, 1);
    let state = paired_app_state(&head);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let response = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, head.manifest_id, None), &phone.bearer))
        .await
        .unwrap();
    let declared: usize = response.headers()[header::CONTENT_LENGTH].to_str().unwrap().parse().unwrap();
    let mut body = response.into_body();
    let first = body.frame().await.expect("a first frame").expect("delivered");
    assert!(first.data_ref().is_some_and(|data| !data.is_empty()));
    head.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM device_vehicle_grants WHERE device_id = ?1",
            [phone.device_id.to_string()],
        )
        .unwrap();
    // The grant is rechecked on a short interval; the body ends in an error.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let mut received = first.data_ref().map_or(0, |data| data.len());
    let mut failed = false;
    while let Some(next) = body.frame().await {
        match next {
            Ok(frame) => received += frame.data_ref().map_or(0, |data| data.len()),
            Err(_) => {
                failed = true;
                break;
            }
        }
    }
    assert!(failed && received < declared, "delivery stopped after the de-grant");
    drop(first);
    assert_bundle_slots_released(&state).await;
}

#[tokio::test]
async fn bundle_is_advertised_only_to_a_client_that_selected_the_profile() {
    let head = bulk_head(1, 1);
    let discover = |app: Router, values: Vec<&'static str>| async move {
        let mut request = Request::builder().uri("/.well-known/teslatlas-hub");
        for value in values {
            request = request.header(SYNC_PROFILE_HEADER, value);
        }
        let response = app.oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body(response).await).unwrap();
        payload["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|token| token.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let paired = paired_router(head.store.clone(), &head.key);
    let plain = discover(paired.clone(), vec![]).await;
    assert_eq!(plain.last().map(String::as_str), Some("auth.revoke"));
    assert!(!plain.contains(&"sync.pack_bundle".to_owned()));
    let selected = discover(paired.clone(), vec!["hub-sync-v1@1.6.0"]).await;
    let mut expected = plain.clone();
    expected.push("sync.pack_bundle".to_owned());
    assert_eq!(selected, expected, "the token follows the 1.3.0 tokens");
    for values in [
        vec!["hub-sync-v1@1.4.0"],
        vec!["hub-sync-v1@1.6.0", "hub-sync-v1@1.6.0"],
        vec!["hub-sync-v1@1.6.0", "hub-sync-v1@1.4.0"],
    ] {
        assert_eq!(discover(paired.clone(), values).await, plain);
    }
    // Without the cursor key there are no packs and so no bundle.
    let unsigned = router(head.store.clone());
    assert!(!discover(unsigned, vec!["hub-sync-v1@1.6.0"]).await.contains(&"sync.pack_bundle".to_owned()));
}

// ---- the per-pack route's verified-file cache -------------------------------

fn test_slot() -> (tokio::sync::OwnedSemaphorePermit, PackDeviceSlot) {
    let slots = Arc::new(tokio::sync::Semaphore::new(1));
    (
        slots.try_acquire_owned().unwrap(),
        PackDeviceSlot {
            device_id: Uuid::new_v4(),
            counts: Arc::new(Mutex::new(HashMap::new())),
            authorization: None,
        },
    )
}

async fn serve_pack(cache: &PackServeCache, stored: &StoredPack, range: Option<&str>) -> Response {
    let (permit, slot) = test_slot();
    pack_stream::stream_pack(
        stored.clone(),
        Ok(range),
        permit,
        slot,
        true,
        "application/vnd.teslatlas.sync-pack",
        cache,
    )
    .await
}

#[tokio::test]
async fn a_checked_pack_file_is_not_hashed_again_until_the_file_moves() {
    let head = bulk_head(2, 1);
    let digest = head.digests[0];
    let path = pack_file(&head, digest);
    let original = fs::read(&path).unwrap();
    let stored = StoredPack { digest, compressed_bytes: original.len() as u64, path: path.clone() };
    // A settle time of zero lets a test file count as old enough to trust.
    let cache = PackServeCache::with_settle_seconds(0);
    let hashed = || cache.hashed.load(Ordering::SeqCst);

    let first = serve_pack(&cache, &stored, None).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(body(first).await, original);
    assert_eq!(hashed(), 1);
    // Whole, ranged and repeated requests stream from the file unchecked.
    let again = serve_pack(&cache, &stored, None).await;
    assert_eq!(body(again).await, original);
    let ranged = serve_pack(&cache, &stored, Some("bytes=10-19")).await;
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(ranged.headers()[header::CONTENT_RANGE], format!("bytes 10-19/{}", original.len()));
    assert_eq!(body(ranged).await, original[10..20]);
    let suffix = serve_pack(&cache, &stored, Some("bytes=-5")).await;
    assert_eq!(body(suffix).await, original[original.len() - 5..]);
    assert_eq!(hashed(), 1, "nothing was hashed again");

    // The same size, different bytes: the file moved, so it is checked and refused.
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o644);
    fs::set_permissions(&path, permissions).unwrap();
    let mut damaged = original.clone();
    damaged[0] ^= 0xff;
    fs::write(&path, &damaged).unwrap();
    assert_eq!(serve_pack(&cache, &stored, None).await.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(serve_pack(&cache, &stored, Some("bytes=0-9")).await.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(hashed(), 3);
    // Put the real bytes back: checked once more, then trusted again.
    fs::write(&path, &original).unwrap();
    assert_eq!(body(serve_pack(&cache, &stored, None).await).await, original);
    assert_eq!(body(serve_pack(&cache, &stored, None).await).await, original);
    assert_eq!(hashed(), 4);
}

#[tokio::test]
async fn a_file_touched_inside_the_settle_window_is_hashed_every_time() {
    let head = bulk_head(1, 1);
    let digest = head.digests[0];
    let path = pack_file(&head, digest);
    // Touch it now, so its change time is inside the default window however
    // long the fixture took to build.
    fs::File::open(&path).unwrap().set_modified(SystemTime::now()).unwrap();
    let stored = StoredPack { digest, compressed_bytes: fs::metadata(&path).unwrap().len(), path };
    let cache = PackServeCache::default();
    for round in 1..=3 {
        assert_eq!(serve_pack(&cache, &stored, None).await.status(), StatusCode::OK);
        assert_eq!(cache.hashed.load(Ordering::SeqCst), round, "a just-written file is never trusted");
    }
}

// ---- the served-head cache --------------------------------------------------

/// Publish a successor head of the fixture's vehicle and make it the public one.
fn rotate_head(head: &BulkHead, name: &str, updates: u32) -> crate::db::PendingPhysicalV3Admission {
    let store = &head.store;
    let prior = store
        .pending_physical_v3_admission_for_vehicle(head.vehicle_id)
        .expect("prior head")
        .expect("a head");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (_, candidate) =
        crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source_and_sequence(
            &head._temp.path().join(name), store, &head.key, updates, "bulk-head", prior.head_sequence + 1);
    let at = current_epoch_ms().expect("clock");
    let next = store
        .rotate_pending_physical_v3_admission_at(&gate, candidate, at)
        .expect("rotation");
    store
        .activate_pending_physical_v3_rotation_at(&gate, prior.vehicle_id, &prior.receipt_id, at)
        .expect("public successor");
    next
}

#[test]
fn the_head_cache_agrees_with_a_fresh_lookup_loads_once_and_sees_a_rotation_at_once() {
    let head = bulk_head(3, 1);
    let phone = pair_phone(&head.store, "phone");
    let scope = crate::db::VehicleScope::Device(phone.device_id);
    let store = &head.store;
    let cache = crate::db::ServedHeadCache::default();
    let opens = || store.instrumentation().read_only_opens.load(Ordering::SeqCst);
    // The same answer, Debug-for-Debug, as the lookup that loads the head itself.
    let agree = |digest: Sha256Digest| -> bool {
        let fresh = store.pending_physical_v3_pack_for_digest(digest, scope);
        let cached = store.pending_physical_v3_pack_for_digest_with(digest, scope, Some(&cache));
        assert_eq!(format!("{fresh:?}"), format!("{cached:?}"), "{digest}");
        matches!(cached, Ok(Some(_)))
    };
    assert!(head.digests.iter().all(|digest| agree(*digest)), "the head's packs are served");
    assert!(!agree(Sha256Digest::of_bytes(b"not a pack")));

    let before = opens();
    for _ in 0..10 {
        store.pending_physical_v3_pack_for_digest_with(head.digests[0], scope, Some(&cache)).unwrap().unwrap();
    }
    let cached = opens() - before;
    let before = opens();
    for _ in 0..10 {
        store.pending_physical_v3_pack_for_digest(head.digests[0], scope).unwrap().unwrap();
    }
    let fresh = opens() - before;
    assert!(cached * 3 <= fresh, "a cached lookup opens {cached} connections per ten, a fresh one {fresh}");

    // A rotation is a catalogue commit: the very next lookup answers for the new head.
    let next = rotate_head(&head, "successor", 4);
    let successor: Vec<Sha256Digest> = next.manifest.chunks.iter().map(|chunk| chunk.sha256).collect();
    assert!(successor.iter().all(|digest| agree(*digest)), "the successor's packs are served at once");
    for digest in &head.digests {
        agree(*digest);
    }
    match cache.served_head(store, head.vehicle_id).unwrap() {
        crate::db::ServedHeadState::Served(served) => assert_eq!(served.snapshot_id, next.snapshot_id),
        other => panic!("expected the successor head, got {other:?}"),
    }
    // A vehicle with no physical head is Absent, as the bootstrap path sees it.
    assert!(matches!(
        cache.served_head(store, Uuid::new_v4()).unwrap(),
        crate::db::ServedHeadState::Absent
    ));
}

#[tokio::test]
async fn a_rotation_ends_the_bundle_of_the_old_manifest_at_once() {
    let head = bulk_head(3, 1);
    let app = paired_router(head.store.clone(), &head.key);
    let phone = pair_phone(&head.store, "phone");
    assert_eq!(bundle_status(&app, head.vehicle_id, head.manifest_id, &phone.bearer).await, StatusCode::OK);
    // The cache is warm now; the successor must still be the only manifest served.
    let next = rotate_head(&head, "successor", 4);
    assert_eq!(bundle_status(&app, head.vehicle_id, head.manifest_id, &phone.bearer).await, StatusCode::NOT_FOUND);
    let fresh = app
        .clone()
        .oneshot(authorised_get(&bundle_uri(head.vehicle_id, next.snapshot_id, None), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(fresh.status(), StatusCode::OK);
    assert_eq!(parse_frames(&body(fresh).await).len(), next.manifest.chunks.len());
}

// ---- loopback throughput ----------------------------------------------------

async fn serve_on_loopback(app: Router) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("loopback listener");
    let address = listener.local_addr().expect("listener address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("loopback server");
    });
    address
}

/// One curl run over \`urls\` on a single reused connection; the bytes it
/// received and the seconds it took.
async fn curl_urls(bearer: String, urls: Vec<String>) -> (u64, f64) {
    tokio::task::spawn_blocking(move || {
        let started = std::time::Instant::now();
        // `-o` binds to one URL, so every URL names its own sink.
        let mut command = std::process::Command::new("curl");
        command
            .args(["-s", "-H"])
            .arg(format!("Authorization: Bearer {bearer}"))
            .args(["-w", "%{size_download} %{http_code}\n"]);
        for url in &urls {
            command.args(["-o", "/dev/null"]).arg(url);
        }
        let output = command.output().expect("curl runs");
        let seconds = started.elapsed().as_secs_f64();
        let mut bytes = 0_u64;
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let mut fields = line.split_whitespace();
            let size: u64 = fields.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            assert_eq!(fields.next(), Some("200"), "every transfer succeeds: {line}");
            bytes += size;
        }
        (bytes, seconds)
    })
    .await
    .expect("curl task")
}

fn env_number(name: &str, default: u32) -> u32 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

/// Whole-set transfer over a real loopback socket with curl: every pack by its
/// own request, two streams at a time (the per-device limit).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run in release with --nocapture"]
async fn pack_delivery_measure_loopback_per_pack() {
    let head = bulk_head(env_number("FFS_LOOP_CHUNKS", 300), env_number("FFS_LOOP_ROWS", 7_000));
    let total: u64 = head.digests.iter().map(|d| std::fs::metadata(pack_file(&head, *d)).unwrap().len()).sum();
    eprintln!("loopback fixture: {} packs, {:.1} MB", head.digests.len(), total as f64 / 1e6);
    let address = serve_on_loopback(paired_router(head.store.clone(), &head.key)).await;
    let phone = pair_phone(&head.store, "phone");
    let urls: Vec<String> = head.digests.iter().map(|d| format!("http://{address}{}", pack_path(*d))).collect();
    let started = std::time::Instant::now();
    let halves: Vec<Vec<String>> = urls.chunks(urls.len().div_ceil(2)).map(<[String]>::to_vec).collect();
    let runs = futures_util::future::join_all(halves.into_iter().map(|half| curl_urls(phone.bearer.clone(), half))).await;
    let wall = started.elapsed().as_secs_f64();
    let bytes: u64 = runs.iter().map(|run| run.0).sum();
    eprintln!("per-pack, 2 streams: {} packs, {:.2} MB/s over {:.1} s", head.digests.len(), bytes as f64 / 1e6 / wall, wall);
}

/// Whole-set transfer over a real loopback socket: one bundle request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run in release with --nocapture"]
async fn pack_delivery_measure_loopback_bundle() {
    let head = bulk_head(env_number("FFS_LOOP_CHUNKS", 300), env_number("FFS_LOOP_ROWS", 7_000));
    let total: u64 = head.digests.iter().map(|d| std::fs::metadata(pack_file(&head, *d)).unwrap().len()).sum();
    eprintln!("loopback fixture: {} packs, {:.1} MB", head.digests.len(), total as f64 / 1e6);
    let address = serve_on_loopback(paired_router(head.store.clone(), &head.key)).await;
    let phone = pair_phone(&head.store, "phone");
    let url = format!("http://{address}{}", bundle_uri(head.vehicle_id, head.manifest_id, None));
    for round in 1..=3 {
        let (bytes, seconds) = curl_urls(phone.bearer.clone(), vec![url.clone()]).await;
        assert_eq!(bytes, total + 44 * head.digests.len() as u64);
        eprintln!("bundle round {round}: {:.1} MB in {:.2} s = {:.1} MB/s", bytes as f64 / 1e6, seconds, bytes as f64 / 1e6 / seconds);
    }
}
