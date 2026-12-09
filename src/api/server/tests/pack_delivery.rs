// SPDX-License-Identifier: AGPL-3.0-only

//! Pack delivery fixtures and measurements for the first-sync path: a
//! many-chunk physical head of synthetic packs served through the paired
//! router. The measurement tests are ignored; run them in a release build:
//! `cargo test --release --lib pack_delivery_measure -- --ignored --nocapture`.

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

/// Deterministic incompressible text, so a stored pack is about
/// `version_bytes / 2` bytes after zstd.
fn noise_hex(seed: u64, length: usize) -> String {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut text = String::with_capacity(length);
    while text.len() < length {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        text.push_str(&format!("{state:016x}"));
    }
    text.truncate(length);
    text
}

/// A public physical head of `chunks` packs, each carrying one update row
/// with `version_bytes` bytes of noise.
pub(super) fn bulk_head(chunks: u32, version_bytes: usize) -> BulkHead {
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
            max_rows: u64::from(chunks) + 3,
            max_stage_bytes: 4 * 1024 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("stage");
    seed_roots(&mut stage);
    for id in 10..10 + i32::try_from(chunks).expect("chunk count") {
        let update = SourceDbUpdatePhysicalV2_2 {
            id,
            car_id: 1,
            start_date_pg_us: i64::from(id) * 1_000_000,
            end_date_pg_us: None,
            version: Some(noise_hex(u64::try_from(id).expect("id"), version_bytes)),
        };
        stage
            .insert(SourceDbStageTable::Updates, i64::from(id), &update)
            .expect("update");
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
            max_rows_per_chunk: 4,
            max_projected_json_bytes: 8 * 1024 * 1024,
        },
    )
    .expect("candidate");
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

fn cpu_seconds() -> f64 {
    let usage = rustix::process::getrusage(rustix::process::RusageWho::Self_);
    let seconds = |value: rustix::time::Timespec| value.tv_sec as f64 + value.tv_nsec as f64 / 1e9;
    seconds(usage.utime) + seconds(usage.stime)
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
    let version_bytes: usize =
        std::env::var("FFS_VERSION_BYTES").ok().and_then(|v| v.parse().ok()).unwrap_or(290_000);
    let build = std::time::Instant::now();
    let head = bulk_head(chunks, version_bytes);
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
    response.into_body().collect().await.unwrap().to_bytes().len()
}
