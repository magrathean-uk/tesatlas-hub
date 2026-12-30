// SPDX-License-Identifier: AGPL-3.0-only

//! The live wait route (hub-sync-v1@1.7.0): wake latency, the timeout, who may
//! wait, the one-waiter-per-device and global bounds, what frees a slot, and
//! discovery. Real SQLite stores and the real paired router; synthetic data.
//! The idle-cost measurement is ignored; run it on Linux, optimised (the
//! release profile refuses the test-only features):
//! `CARGO_PROFILE_DEV_OPT_LEVEL=3 CARGO_PROFILE_TEST_OPT_LEVEL=3 cargo test --lib live_wait_idle_cost -- --ignored --nocapture`.

use super::pack_delivery::{Phone, authorised_get, bulk_head, pair_phone};
use super::*;
use crate::api::server::live_wait::{LiveChange, LivePublisher, LiveState, LiveWait, MAX_WAITERS};
use std::time::Instant as StdInstant;

struct Fixture {
    store: HubStore,
    key: CursorKey,
    vehicle_id: Uuid,
    live: Arc<LiveWait>,
    state: AppState,
    app: Router,
    _temp: tempfile::TempDir,
}

fn state_for(store: &HubStore, key: &CursorKey, live: &Arc<LiveWait>) -> AppState {
    AppState::new(
        store.clone(),
        false,
        true,
        true,
        Some(ManifestSigning::from_cursor_key(key)),
        Some(key.clone()),
        None,
    )
    .with_live_wait(Arc::clone(live))
}

fn fixture_with(live: LiveWait) -> Fixture {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x5c; 32]);
    let source = store
        .register_source(&SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "live-wait"), 1_000)
        .expect("source");
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "1"), 1_000)
        .expect("vehicle");
    let live = Arc::new(live);
    let state = state_for(&store, &key, &live);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    Fixture { store, key, vehicle_id: vehicle.vehicle_id, live, state, app, _temp: temp }
}

fn fixture() -> Fixture {
    fixture_with(LiveWait::new())
}

fn wait_uri(vehicle: Uuid, query: &str) -> String {
    format!("/v1/vehicles/{vehicle}/sync/wait?{query}")
}

/// A wait of `phone` running in the background.
fn start_wait(app: &Router, vehicle: Uuid, query: &str, phone: &Phone) -> tokio::task::JoinHandle<(Response, StdInstant)> {
    let (app, uri, bearer) = (app.clone(), wait_uri(vehicle, query), phone.bearer.clone());
    tokio::spawn(async move {
        let response = app.oneshot(authorised_get(&uri, &bearer)).await.unwrap();
        (response, StdInstant::now())
    })
}

async fn json_of(response: Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).expect("JSON body")
}

async fn status_of(app: &Router, uri: &str, bearer: &str) -> StatusCode {
    app.clone().oneshot(authorised_get(uri, bearer)).await.unwrap().status()
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

/// Until `count` waits are held. Each checks its bearer off this thread first,
/// so how soon it registers depends on the host.
async fn held(live: &LiveWait, count: usize) {
    for _ in 0..400 {
        if live.waiting() == count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{} of {count} waits are held", live.waiting());
}

/// Until the vehicle's first catalogue sample is taken (a first wait reads it
/// before it starts waiting), so a change made next is a change to be seen.
async fn sampled(live: &LiveWait, vehicle: Uuid) {
    for _ in 0..200 {
        if live.sampled(vehicle) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("no first sample");
}

#[tokio::test]
async fn a_wait_wakes_under_a_second_after_a_publication() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let LiveState { live_sequence: before, head_sequence } = f.live.state(f.vehicle_id);
    let started = StdInstant::now();
    let waiting = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={before}&timeout_s=20"), &phone);
    held(&f.live, 1).await;
    settle().await;
    assert!(!waiting.is_finished(), "nothing was published, so the wait stays open");

    let published = StdInstant::now();
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    let (response, answered) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    println!("publication wake: {:?} after the publication", answered.duration_since(published));
    assert!(answered.duration_since(published) < Duration::from_secs(1), "woke {:?} after the publication", answered.duration_since(published));
    assert!(started.elapsed() < Duration::from_secs(5), "the wait did not run to its timeout");
    let body = json_of(response).await;
    assert_eq!(body, serde_json::json!({ "live_sequence": before + 1, "head_sequence": head_sequence }));
}

#[tokio::test]
async fn a_head_change_wakes_a_wait_and_reports_the_head() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id);
    let waiting = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={}&timeout_s=20", current.live_sequence), &phone);
    sampled(&f.live, f.vehicle_id).await;
    f.live.publish(f.vehicle_id, LiveChange::Head { head_sequence: 7 });
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["head_sequence"], 7);
    assert_eq!(body["live_sequence"], current.live_sequence + 1);
    // The same head again is not news.
    let before = f.live.state(f.vehicle_id);
    f.live.publish(f.vehicle_id, LiveChange::Head { head_sequence: 7 });
    assert_eq!(f.live.state(f.vehicle_id), before);
    // A journal sequence is adopted only when it is ahead.
    f.live.publish(f.vehicle_id, LiveChange::Live { live_sequence: 1 });
    assert_eq!(f.live.state(f.vehicle_id), before);
    f.live.publish(f.vehicle_id, LiveChange::Live { live_sequence: before.live_sequence + 10 });
    assert_eq!(f.live.state(f.vehicle_id).live_sequence, before.live_sequence + 10);
}

#[tokio::test]
async fn a_wait_answers_204_at_its_timeout() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id).live_sequence;
    let started = StdInstant::now();
    let response = f
        .app
        .clone()
        .oneshot(authorised_get(&wait_uri(f.vehicle_id, &format!("after_live_sequence={current}&timeout_s=1")), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(body_is_empty(response).await);
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(950) && elapsed < Duration::from_millis(4000), "waited {elapsed:?}");
    assert_eq!(f.live.waiting(), 0, "the waiter is gone at the end");
}

async fn body_is_empty(response: Response) -> bool {
    response.into_body().collect().await.unwrap().to_bytes().is_empty()
}

#[tokio::test]
async fn a_caller_that_is_behind_is_answered_at_once() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id);
    // Zero (never synced), and a sequence above ours (the Hub restarted).
    for after in [0, current.live_sequence + 1_000] {
        let started = StdInstant::now();
        let response = f
            .app
            .clone()
            .oneshot(authorised_get(&wait_uri(f.vehicle_id, &format!("after_live_sequence={after}&timeout_s=20")), &phone.bearer))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "after_live_sequence={after}");
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(json_of(response).await["live_sequence"], current.live_sequence);
    }
    // A head the caller does not hold is news too.
    let response = f
        .app
        .clone()
        .oneshot(authorised_get(
            &wait_uri(f.vehicle_id, &format!("after_live_sequence={}&after_head_sequence=9&timeout_s=20", current.live_sequence)),
            &phone.bearer,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn bad_queries_are_refused_before_a_waiter_is_taken() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    for query in [
        "",
        "timeout_s=5",
        "after_live_sequence=",
        "after_live_sequence=-1",
        "after_live_sequence=1x",
        "after_live_sequence=1&after_live_sequence=2",
        "after_live_sequence=1&timeout_s=0",
        "after_live_sequence=1&timeout_s=26",
        "after_live_sequence=1&timeout_s=",
        "after_live_sequence=1&after_head_sequence=a",
        "after_live_sequence=1&extra=1",
        "after_live_sequence=99999999999999999999999",
    ] {
        assert_eq!(
            status_of(&f.app, &wait_uri(f.vehicle_id, query), &phone.bearer).await,
            StatusCode::BAD_REQUEST,
            "query {query:?}"
        );
    }
    assert_eq!(f.live.waiting(), 0);
}

#[tokio::test]
async fn a_wait_is_refused_without_a_bearer_for_a_revoked_device_and_for_an_ungranted_vehicle() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let uri = wait_uri(f.vehicle_id, "after_live_sequence=1&timeout_s=1");
    let bare = Request::builder().uri(&uri).body(Body::empty()).unwrap();
    assert_eq!(f.app.clone().oneshot(bare).await.unwrap().status(), StatusCode::UNAUTHORIZED);
    assert_eq!(status_of(&f.app, &uri, "not-a-bearer").await, StatusCode::UNAUTHORIZED);

    // A device granted another vehicle only is told what an unknown vehicle is told.
    let other_source = f
        .store
        .register_source(&SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "other"), 1_000)
        .expect("source");
    let other = f
        .store
        .register_vehicle(&VehicleDescriptor::new(other_source.source_id, "2"), 1_000)
        .expect("vehicle")
        .vehicle_id;
    let now = current_epoch_ms().expect("clock");
    let invitation = f
        .store
        .create_pairing_with_scope("only other", now - 1, i64::MAX, &crate::db::PairingScope::Vehicles(vec![other]))
        .expect("invitation");
    let narrow = f
        .store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "narrow", now)
        .expect("claim")
        .access_token
        .as_bearer()
        .to_owned();
    let ungranted = f.app.clone().oneshot(authorised_get(&uri, &narrow)).await.unwrap();
    let unknown = f
        .app
        .clone()
        .oneshot(authorised_get(&wait_uri(Uuid::new_v4(), "after_live_sequence=1&timeout_s=1"), &narrow))
        .await
        .unwrap();
    assert_eq!(ungranted.status(), StatusCode::NOT_FOUND);
    assert_eq!(ungranted.status(), unknown.status());
    assert_eq!(json_of(ungranted).await, json_of(unknown).await);
    assert_eq!(status_of(&f.app, &wait_uri(Uuid::nil(), "after_live_sequence=1"), &phone.bearer).await, StatusCode::NOT_FOUND);

    // Revoked before the wait.
    f.store.revoke_device(phone.device_id).expect("revoke");
    assert_eq!(status_of(&f.app, &uri, &phone.bearer).await, StatusCode::UNAUTHORIZED);
    assert_eq!(f.live.waiting(), 0, "a refused request never held a waiter");
}

#[tokio::test]
async fn a_revoked_device_or_a_removed_grant_ends_an_open_wait() {
    let f = fixture();
    let current = f.live.state(f.vehicle_id).live_sequence;
    let query = format!("after_live_sequence={current}&timeout_s=25");

    let revoked = pair_phone(&f.store, "revoked");
    let waiting = start_wait(&f.app, f.vehicle_id, &query, &revoked);
    held(&f.live, 1).await;
    settle().await;
    // The rechecks are timers: a paused clock runs to them at once. It stands
    // still while a blocking read of the store is under way.
    tokio::time::pause();
    let revoked_at = tokio::time::Instant::now();
    f.store.revoke_device(revoked.device_id).expect("revoke");
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(revoked_at.elapsed() < Duration::from_secs(9), "ended {:?} after the revocation", revoked_at.elapsed());

    let degranted = pair_phone(&f.store, "degranted");
    let waiting = start_wait(&f.app, f.vehicle_id, &query, &degranted);
    held(&f.live, 1).await;
    settle().await;
    f.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM device_vehicle_grants WHERE device_id = ?1 AND vehicle_id = ?2",
            [degranted.device_id.to_string(), f.vehicle_id.to_string()],
        )
        .unwrap();
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(f.live.waiting(), 0);
}

#[tokio::test]
async fn a_second_wait_of_a_device_replaces_the_first() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id).live_sequence;
    let query = format!("after_live_sequence={current}&timeout_s=20");
    let first = start_wait(&f.app, f.vehicle_id, &query, &phone);
    held(&f.live, 1).await;
    let second = start_wait(&f.app, f.vehicle_id, &query, &phone);
    let (replaced, _) = tokio::time::timeout(Duration::from_secs(2), first).await.expect("the first wait ends at once").unwrap();
    assert_eq!(replaced.status(), StatusCode::CONFLICT);
    assert!(body_is_empty(replaced).await);
    assert!(!second.is_finished(), "the replacement keeps waiting");
    assert_eq!(f.live.waiting(), 1, "still one waiter for the device");
    assert_eq!(f.live.users(f.vehicle_id), 1);

    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    let (woken, _) = second.await.unwrap();
    assert_eq!(woken.status(), StatusCode::OK);
    assert_eq!(f.live.waiting(), 0);
    assert_eq!(f.live.users(f.vehicle_id), 0);
}

#[tokio::test]
async fn the_global_waiter_cap_refuses_a_further_device_and_frees_with_each_waiter() {
    assert_eq!(MAX_WAITERS, 64);
    let f = fixture_with(LiveWait::new().with_max_waiters(3));
    let current = f.live.state(f.vehicle_id).live_sequence;
    let query = format!("after_live_sequence={current}&timeout_s=20");
    let phones: Vec<Phone> = (0..5).map(|n| pair_phone(&f.store, &format!("phone {n}"))).collect();
    let mut open: Vec<_> = phones[..3].iter().map(|phone| start_wait(&f.app, f.vehicle_id, &query, phone)).collect();
    held(&f.live, 3).await;

    let refused = f.app.clone().oneshot(authorised_get(&wait_uri(f.vehicle_id, &query), &phones[3].bearer)).await.unwrap();
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused.headers()[header::RETRY_AFTER], "5");
    // A device that already waits replaces its own waiter instead of being refused.
    let again = start_wait(&f.app, f.vehicle_id, &query, &phones[0]);
    let (replaced, _) = open.remove(0).await.unwrap();
    assert_eq!(replaced.status(), StatusCode::CONFLICT);
    open.push(again);
    assert_eq!(f.live.waiting(), 3);

    // One waiter leaves; the refused device now gets in.
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    for waiting in open.drain(..) {
        assert_eq!(waiting.await.unwrap().0.status(), StatusCode::OK);
    }
    assert_eq!(f.live.waiting(), 0);
    let admitted = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={}&timeout_s=1", current + 1), &phones[3]);
    held(&f.live, 1).await;
    assert_eq!(admitted.await.unwrap().0.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_client_that_disconnects_frees_its_slot() {
    let f = fixture_with(LiveWait::new().with_max_waiters(1));
    let current = f.live.state(f.vehicle_id).live_sequence;
    let query = format!("after_live_sequence={current}&timeout_s=20");
    let phone = pair_phone(&f.store, "phone");
    let other = pair_phone(&f.store, "other");
    let waiting = start_wait(&f.app, f.vehicle_id, &query, &phone);
    held(&f.live, 1).await;
    assert_eq!(f.live.users(f.vehicle_id), 1);
    let full = f.app.clone().oneshot(authorised_get(&wait_uri(f.vehicle_id, &query), &other.bearer)).await.unwrap();
    assert_eq!(full.status(), StatusCode::SERVICE_UNAVAILABLE);

    // The server drops the handler when the client goes away; dropping the
    // request future is the same event.
    waiting.abort();
    settle().await;
    assert_eq!(f.live.waiting(), 0);
    assert_eq!(f.live.users(f.vehicle_id), 0);
    let next = start_wait(&f.app, f.vehicle_id, &query, &other);
    settle().await;
    assert!(!next.is_finished(), "the freed slot is taken by the next device");
    next.abort();
}

#[tokio::test]
async fn waiters_use_no_pack_slot_and_no_in_flight_slot() {
    let f = fixture();
    let current = f.live.state(f.vehicle_id).live_sequence;
    // The longest wait, so a host loaded by a whole suite does not run it out.
    let query = format!("after_live_sequence={current}&timeout_s=25");
    // More waiters than the 32 in-flight requests the other routes share.
    let phones: Vec<Phone> = (0..40).map(|n| pair_phone(&f.store, &format!("phone {n}"))).collect();
    let waits: Vec<_> = phones.iter().map(|phone| start_wait(&f.app, f.vehicle_id, &query, phone)).collect();
    held(&f.live, 40).await;
    assert!(waits.iter().all(|waiting| !waiting.is_finished()), "all forty are open");
    assert_eq!(f.state.pack_stream_slots.available_permits(), MAX_ACTIVE_PACK_STREAMS);
    assert!(f.state.pack_streams_by_device.lock().unwrap().is_empty());
    // Ordinary requests are not starved by them.
    assert_eq!(status_of(&f.app, "/healthz", &phones[0].bearer).await, StatusCode::OK);
    assert_eq!(status_of(&f.app, "/v1/vehicles", &phones[0].bearer).await, StatusCode::OK);

    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    for waiting in waits {
        assert_eq!(waiting.await.unwrap().0.status(), StatusCode::OK);
    }
    assert_eq!(f.live.waiting(), 0);
}

#[tokio::test]
async fn a_wait_outlives_the_handler_timeout_of_the_other_routes() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id).live_sequence;
    // Both time limits are tokio timers, so their order holds on a paused clock.
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let response = f
        .app
        .clone()
        .oneshot(authorised_get(&wait_uri(f.vehicle_id, &format!("after_live_sequence={current}&timeout_s=17")), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT, "not the 503 of the 15 s handler timeout");
    assert!(started.elapsed() >= Duration::from_secs(17));
}

#[tokio::test]
async fn a_head_request_checks_the_route_and_does_not_wait() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let request = Request::builder()
        .method("HEAD")
        .uri(wait_uri(f.vehicle_id, "after_live_sequence=1&timeout_s=20"))
        .header(header::AUTHORIZATION, format!("Bearer {}", phone.bearer))
        .body(Body::empty())
        .unwrap();
    let started = StdInstant::now();
    let response = f.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(f.live.waiting(), 0);
}

/// The interim feeder: a head that moves in the catalogue wakes a waiter with
/// no help from the publisher, within the sampler's period.
#[tokio::test]
async fn the_interim_sampler_wakes_a_wait_when_the_head_moves() {
    let head = bulk_head(1, 1);
    let live = Arc::new(LiveWait::new());
    let state = state_for(&head.store, &head.key, &live);
    let app = router_for_state(state, CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");
    let current = live.state(head.vehicle_id).live_sequence;
    let waiting = start_wait(&app, head.vehicle_id, &format!("after_live_sequence={current}&timeout_s=20"), &phone);
    sampled(&live, head.vehicle_id).await;
    settle().await;
    assert!(!waiting.is_finished());
    let head_before = live.state(head.vehicle_id).head_sequence;

    let moved = StdInstant::now();
    head.store
        .open()
        .unwrap()
        .execute("UPDATE pending_physical_v3_admissions SET head_sequence = head_sequence + 1 WHERE vehicle_id = ?1", [head.vehicle_id.to_string()])
        .unwrap();
    let (response, answered) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    // One sampler period plus a read: under a second on a quiet host. The bound
    // here also holds when the whole suite shares a loaded host.
    println!("interim sampler wake: {:?} after the head moved", answered.duration_since(moved));
    assert!(answered.duration_since(moved) < Duration::from_secs(6), "woke {:?} after the head moved", answered.duration_since(moved));
    let body = json_of(response).await;
    assert_eq!(body["head_sequence"], head_before + 1);
    assert_eq!(body["live_sequence"], current + 1);

    // With nobody waiting the sampler stops: a later move is picked up by the
    // next waiter's first read, which reports the change at once.
    settle().await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(live.users(head.vehicle_id), 0);
}

/// Review H-2: on a fresh registry whose vehicle already has a head, the first
/// wait (a caller at 0) is told the catalogue's head, not the placeholder, and
/// the sampler that registration claimed is running, so a later wait at the
/// sequences it was given is woken when the head moves.
#[tokio::test]
async fn a_cold_wait_reports_the_catalogue_head_and_leaves_a_running_sampler() {
    let head = bulk_head(1, 1);
    let published: u64 = head
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT head_sequence FROM pending_physical_v3_admissions WHERE vehicle_id = ?1",
            [head.vehicle_id.to_string()],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
        .try_into()
        .unwrap();
    head.store
        .open()
        .unwrap()
        .execute("UPDATE pending_physical_v3_admissions SET head_sequence = 7 WHERE vehicle_id = ?1", [head.vehicle_id.to_string()])
        .unwrap();
    assert_ne!(published, 0);
    let live = Arc::new(LiveWait::new());
    let state = state_for(&head.store, &head.key, &live);
    let app = router_for_state(state, CorsPolicy::default());
    let phone = pair_phone(&head.store, "phone");

    let first = app
        .clone()
        .oneshot(authorised_get(&wait_uri(head.vehicle_id, "after_live_sequence=0&timeout_s=5"), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let told = json_of(first).await;
    assert_eq!(told["head_sequence"], 7, "the first answer names the catalogue's head: {told}");
    let live_sequence = told["live_sequence"].as_u64().unwrap();

    // The client keeps its actual head and waits at what it was told.
    let query = format!("after_live_sequence={live_sequence}&after_head_sequence=7&timeout_s=8");
    let waiting = start_wait(&app, head.vehicle_id, &query, &phone);
    settle().await;
    assert!(!waiting.is_finished(), "a caller at the current head and sequence waits");
    assert!(live.sampler_running(head.vehicle_id));
    head.store
        .open()
        .unwrap()
        .execute("UPDATE pending_physical_v3_admissions SET head_sequence = 8 WHERE vehicle_id = ?1", [head.vehicle_id.to_string()])
        .unwrap();
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "the running sampler saw the head move");
    assert_eq!(json_of(response).await["head_sequence"], 8);

    // With nobody waiting the sampler stops and clears its flag.
    tokio::time::sleep(Duration::from_millis(1_200)).await;
    assert_eq!(live.users(head.vehicle_id), 0);
    assert!(!live.sampler_running(head.vehicle_id));
}

/// Review H-6: a device revoked (or a grant removed) while its wait is held is
/// not told of a publication that lands before the periodic recheck.
#[tokio::test]
async fn a_publication_after_a_revocation_is_not_answered_to_the_held_wait() {
    let f = fixture();
    let current = f.live.state(f.vehicle_id).live_sequence;
    let query = format!("after_live_sequence={current}&timeout_s=25");

    let revoked = pair_phone(&f.store, "revoked");
    let waiting = start_wait(&f.app, f.vehicle_id, &query, &revoked);
    sampled(&f.live, f.vehicle_id).await;
    settle().await;
    f.store.revoke_device(revoked.device_id).expect("revoke");
    let published = StdInstant::now();
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    let (response, ended) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(ended.duration_since(published) < Duration::from_secs(2), "answered at the publication, not at the timer");

    let degranted = pair_phone(&f.store, "degranted");
    let current = f.live.state(f.vehicle_id).live_sequence;
    let waiting = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={current}&timeout_s=25"), &degranted);
    settle().await;
    f.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM device_vehicle_grants WHERE device_id = ?1 AND vehicle_id = ?2",
            [degranted.device_id.to_string(), f.vehicle_id.to_string()],
        )
        .unwrap();
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(f.live.waiting(), 0);
}

/// A catalogue that cannot be read while a wait is held says nothing about the
/// bearer or the car: the wait ends with the 503 of the other routes, and the
/// App does not ask its owner to pair again.
#[tokio::test]
async fn an_unreadable_catalogue_ends_a_held_wait_as_unavailable() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let current = f.live.state(f.vehicle_id).live_sequence;
    let waiting = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={current}&timeout_s=25"), &phone);
    held(&f.live, 1).await;
    sampled(&f.live, f.vehicle_id).await;
    settle().await;
    let catalogue = f.store.database_path().to_path_buf();
    let away = catalogue.with_extension("away");
    fs::rename(&catalogue, &away).expect("take the catalogue away");
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    let (response, _) = waiting.await.unwrap();
    fs::rename(&away, &catalogue).expect("put it back");
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(!response.headers().contains_key(header::RETRY_AFTER));
    assert!(body_is_empty(response).await);
}

/// Review H-6, second round: a wait whose first catalogue sample is still
/// running when the device is revoked (or loses its grant) and something is
/// published is not told of it: the answer to a caller that is behind (one
/// that matched at registration, or a cold sequence-0 caller) rechecks too.
#[tokio::test]
#[expect(clippy::await_holding_lock, reason = "the held sampler reader is the point of the test")]
async fn a_revocation_during_the_first_sample_is_not_answered_with_published_state() {
    let f = fixture();
    let revoked = pair_phone(&f.store, "revoked");
    let current = f.live.state(f.vehicle_id).live_sequence;
    let held = f.live.hold_sampler(f.vehicle_id);
    let guard = held.lock().unwrap();
    let waiting = start_wait(&f.app, f.vehicle_id, &format!("after_live_sequence={current}&timeout_s=25"), &revoked);
    settle().await;
    assert!(!waiting.is_finished(), "the first sample is held");
    f.store.revoke_device(revoked.device_id).expect("revoke");
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    drop(guard);
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "a revoked device learns nothing new");

    // A cold caller at sequence 0 whose grant goes while the sample runs.
    let f = fixture();
    let degranted = pair_phone(&f.store, "degranted");
    let held = f.live.hold_sampler(f.vehicle_id);
    let guard = held.lock().unwrap();
    let waiting = start_wait(&f.app, f.vehicle_id, "after_live_sequence=0&timeout_s=25", &degranted);
    settle().await;
    assert!(!waiting.is_finished(), "the first sample is held");
    f.store
        .open()
        .unwrap()
        .execute(
            "DELETE FROM device_vehicle_grants WHERE device_id = ?1 AND vehicle_id = ?2",
            [degranted.device_id.to_string(), f.vehicle_id.to_string()],
        )
        .unwrap();
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    drop(guard);
    let (response, _) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // A device that keeps its grant is still answered at once.
    let kept = pair_phone(&f.store, "kept");
    let response = f.app.clone().oneshot(authorised_get(&wait_uri(f.vehicle_id, "after_live_sequence=0&timeout_s=5"), &kept.bearer)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

/// Review H-9: a newly paired 1.7 App fetched the head, got the signed live
/// no-op and waits at the sequence it was given. The catch-up then commits a
/// live step of a read model an earlier turn had already refreshed, so nothing
/// in the catalogue moves with it (the turn found the source unchanged). The
/// wait must still wake: the step is news.
#[tokio::test]
async fn a_live_step_with_nothing_else_moving_wakes_a_held_wait() {
    let _turn = super::hub_sync::LIVE_SLOT_TURN.lock().await;
    let _slot = super::hub_sync::UninstallLiveOverlay;
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x19; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding, candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("head"), &store, &key, 1, "h9-wait", 1);
    store.stage_pending_physical_v3_admission(&gate, candidate).expect("head");
    drop(gate);
    let overlay_dir = temp.path().join("overlay");
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&overlay_dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let bound = overlay
        .catch_up(&store, &key, binding.vehicle_id, &super::hub_sync::NoRoutes, now)
        .await
        .expect("catch-up");
    assert!(
        matches!(bound, crate::runtime::live_overlay::CatchUp::Serving { steps: 0, live_sequence: 0 }),
        "{bound:?}"
    );

    let live = Arc::new(LiveWait::new());
    let app = router_for_state(state_for(&store, &key, &live), CorsPolicy::default());
    let phone = pair_phone(&store, "h9-phone");
    let first = app
        .clone()
        .oneshot(authorised_get(&wait_uri(binding.vehicle_id, "after_live_sequence=0&timeout_s=5"), &phone.bearer))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let told = json_of(first).await;
    let (sequence, head) = (told["live_sequence"].as_u64().unwrap(), told["head_sequence"].as_u64().unwrap());
    let query = format!("after_live_sequence={sequence}&after_head_sequence={head}&timeout_s=10");
    let waiting = start_wait(&app, binding.vehicle_id, &query, &phone);
    settle().await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(!waiting.is_finished(), "nothing new yet: the App waits");

    // What committing live step 1 writes to the head row, in the overlay's own
    // store; the catalogue is untouched.
    let committed = StdInstant::now();
    rusqlite::Connection::open(overlay_dir.join("live.sqlite"))
        .unwrap()
        .execute(
            "UPDATE live_heads SET live_position = 1, high_water = MAX(high_water, 1) WHERE vehicle_id = ?1",
            [binding.vehicle_id.to_string()],
        )
        .unwrap();
    let (response, answered) = waiting.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "the committed step wakes the wait");
    assert!(answered.duration_since(committed) < Duration::from_secs(5), "woken by the sampler, not the timer");
    let body = json_of(response).await;
    assert_ne!(body["live_sequence"].as_u64().unwrap(), sequence);
    assert_eq!(body["head_sequence"].as_u64().unwrap(), head, "the head did not move");
}

fn discovery_capabilities(response: serde_json::Value) -> Vec<String> {
    response["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .map(|token| token.as_str().expect("token").to_owned())
        .collect()
}

async fn discovery_with(app: &Router, profile: Option<&str>) -> Vec<String> {
    let mut request = Request::builder().uri("/.well-known/teslatlas-hub");
    if let Some(profile) = profile {
        request = request.header(SYNC_PROFILE_HEADER, profile);
    }
    let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    discovery_capabilities(json_of(response).await)
}

#[tokio::test]
async fn discovery_names_the_wait_only_to_a_client_that_selected_1_7_0() {
    // The overlay slot is process-wide: no other test installs one meanwhile.
    let _turn = super::hub_sync::LIVE_SLOT_TURN.lock().await;
    let _slot = super::hub_sync::UninstallLiveOverlay;
    crate::runtime::live_overlay::uninstall();
    let f = fixture();
    let plain = discovery_with(&f.app, None).await;
    assert_eq!(plain.last().map(String::as_str), Some("auth.revoke"), "the 1.3.0 document is unchanged: {plain:?}");
    assert!(!plain.iter().any(|token| token == "sync.live_wait" || token == "sync.pack_bundle"));

    let bundle = discovery_with(&f.app, Some("hub-sync-v1@1.6.0")).await;
    assert_eq!(bundle.len(), plain.len() + 1);
    assert_eq!(bundle.last().map(String::as_str), Some("sync.pack_bundle"));

    let wait = discovery_with(&f.app, Some("hub-sync-v1@1.7.0")).await;
    assert_eq!(wait[..plain.len()], plain[..]);
    assert_eq!(wait[plain.len()..], ["sync.pack_bundle", "sync.live_wait"]);

    for other in ["hub-sync-v1@1.5.0", "hub-sync-v1@1.8.0", "hub-sync-v1@1.7.0, hub-sync-v1@1.6.0"] {
        assert_eq!(discovery_with(&f.app, Some(other)).await, plain, "{other}");
    }
    // Two selecting headers are not a selection.
    let doubled = Request::builder()
        .uri("/.well-known/teslatlas-hub")
        .header(SYNC_PROFILE_HEADER, "hub-sync-v1@1.7.0")
        .header(SYNC_PROFILE_HEADER, "hub-sync-v1@1.7.0")
        .body(Body::empty())
        .unwrap();
    let response = f.app.clone().oneshot(doubled).await.unwrap();
    assert_eq!(discovery_capabilities(json_of(response).await), plain);

    // A Hub without the cursor key serves no sync routes and advertises none.
    let keyless = router(f.store.clone());
    let tokens = discovery_with(&keyless, Some("hub-sync-v1@1.7.0")).await;
    assert!(!tokens.iter().any(|token| token == "sync.live_wait" || token == "sync.pack_bundle"), "{tokens:?}");
    let _ = &f.key;

    // A Hub that serves the live overlay names sync.live after the wait, to a
    // client that selected 1.7.0 only; 1.4 to 1.6 clients read what they read before.
    let temp = crate::private_tempdir().expect("private test root");
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&temp.path().join("overlay")).expect("overlay");
    crate::runtime::live_overlay::install(overlay);
    let served = discovery_with(&f.app, Some("hub-sync-v1@1.7.0")).await;
    assert_eq!(served[..plain.len()], plain[..]);
    assert_eq!(served[plain.len()..], ["sync.pack_bundle", "sync.live_wait", "sync.live"]);
    assert_eq!(discovery_with(&f.app, None).await, plain);
    assert_eq!(discovery_with(&f.app, Some("hub-sync-v1@1.6.0")).await, bundle);
    for other in ["hub-sync-v1@1.4.0", "hub-sync-v1@1.5.0"] {
        assert_eq!(discovery_with(&f.app, Some(other)).await, plain, "{other}");
    }
    let keyless_served = discovery_with(&keyless, Some("hub-sync-v1@1.7.0")).await;
    assert!(!keyless_served.iter().any(|token| token == "sync.live"), "{keyless_served:?}");
}

/// 64 idle waiters on one vehicle for twenty seconds: the CPU the process
/// spends, from /proc (Linux).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "measurement; run on Linux, optimised, with --nocapture"]
async fn live_wait_idle_cost() {
    fn cpu_ticks() -> u64 {
        let stat = std::fs::read_to_string("/proc/self/stat").expect("/proc/self/stat");
        let fields: Vec<&str> = stat.rsplit_once(')').expect("comm").1.split_whitespace().collect();
        fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap()
    }
    /// CPU ticks per thread name, to see which pool spends them.
    fn thread_ticks() -> std::collections::BTreeMap<String, u64> {
        let mut by_name = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir("/proc/self/task").expect("tasks").flatten() {
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { continue };
            let (head, tail) = stat.split_once('(').map(|(_, rest)| rest).and_then(|rest| rest.rsplit_once(')')).expect("stat");
            let fields: Vec<&str> = tail.split_whitespace().collect();
            *by_name.entry(head.to_owned()).or_insert(0) += fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
        }
        by_name
    }
    let f = fixture();
    let current = f.live.state(f.vehicle_id).live_sequence;
    let waiters = std::env::var("LIVE_WAIT_WAITERS").ok().and_then(|value| value.parse().ok()).unwrap_or(MAX_WAITERS);
    let phones: Vec<Phone> = (0..waiters).map(|n| pair_phone(&f.store, &format!("phone {n}"))).collect();
    let query = format!("after_live_sequence={current}&timeout_s=25");
    let waits: Vec<_> = phones.iter().map(|phone| start_wait(&f.app, f.vehicle_id, &query, phone)).collect();
    for _ in 0..200 {
        if f.live.waiting() == waiters {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(f.live.waiting(), waiters);
    sampled(&f.live, f.vehicle_id).await;
    let (ticks_before, threads_before, wall) = (cpu_ticks(), thread_ticks(), StdInstant::now());
    tokio::time::sleep(Duration::from_secs(20)).await;
    let (ticks, seconds) = (cpu_ticks() - ticks_before, wall.elapsed().as_secs_f64());
    // Ticks are 1/100 s, so ticks / seconds is the percentage of one core.
    println!("{waiters} idle waiters: {ticks} ticks (1/100 s) of CPU in {seconds:.1} s = {:.2} % of one core", ticks as f64 / seconds);
    for (name, after) in thread_ticks() {
        let spent = after.saturating_sub(threads_before.get(&name).copied().unwrap_or(0));
        if spent > 0 {
            println!("  {name}: {spent} ticks");
        }
    }
    println!("  still waiting: {}", f.live.waiting());
    f.live.publish(f.vehicle_id, LiveChange::ViewRefreshed);
    for waiting in waits {
        assert_eq!(waiting.await.unwrap().0.status(), StatusCode::OK);
    }
}

/// What each catalogue call of a wait costs, one thread, 200 calls each.
#[test]
#[ignore = "measurement; run on Linux, optimised, with --nocapture"]
fn live_wait_call_costs() {
    let f = fixture();
    let phone = pair_phone(&f.store, "phone");
    let time = |name: &str, call: &dyn Fn()| {
        let started = StdInstant::now();
        for _ in 0..200 {
            call();
        }
        println!("{name}: {:?} per call", started.elapsed() / 200);
    };
    time("authenticate_device", &|| {
        f.store.authenticate_device(&phone.bearer).unwrap().unwrap();
    });
    time("vehicle_accessible", &|| {
        assert!(f.store.vehicle_accessible(VehicleScope::Device(phone.device_id), f.vehicle_id, VehicleVisibility::Active).unwrap());
    });
    time("open (writable)", &|| {
        drop(f.store.open().unwrap());
    });
    time("v2_head", &|| {
        f.store.v2_head(f.vehicle_id).unwrap();
    });
    time("history_refresh_basis", &|| {
        f.store.history_refresh_basis(f.vehicle_id).unwrap();
    });
}
