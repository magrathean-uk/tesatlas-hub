// SPDX-License-Identifier: AGPL-3.0-only

//! What one request may cost the others: a busy database writer, a device that
//! is not paired, and a client that asks for changes again and again.

use super::pack_delivery::{authorised_get, bulk_head, pair_phone};
use super::*;
use std::time::Instant as StdInstant;

fn plain_get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

fn claim_request(pairing_id: impl std::fmt::Display, body: Body) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(format!("/v1/pairings/{pairing_id}/claim"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(body)
        .unwrap()
}

/// A long commit holds SQLite's write lock. The requests that must write wait
/// for it off the runtime, so the one runtime thread still answers the others.
#[tokio::test]
async fn a_busy_writer_does_not_stop_the_requests_that_only_read() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path()).expect("store");
    let app = paired_router(store.clone(), &CursorKey::from_bytes([0x71; 32]));
    let phone = pair_phone(&store, "phone");
    let now = current_epoch_ms().expect("clock");
    let invitation = store.create_pairing("second", now - 1, i64::MAX).expect("invitation");
    let claim = serde_json::json!({"secret": invitation.secret(), "device_name": "second"});

    let mut writer = store.open().expect("writer");
    let commit = writer
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .expect("hold the write lock");
    let started = StdInstant::now();
    // The first use of a bearer stamps it, and a claim opens with a write.
    let listing = tokio::spawn(app.clone().oneshot(authorised_get("/v1/vehicles", &phone.bearer)));
    let claiming = tokio::spawn(
        app.clone()
            .oneshot(claim_request(invitation.pairing_id, Body::from(claim.to_string()))),
    );
    // The history routes check the bearer before they look the vehicle up.
    let history = tokio::spawn(app.clone().oneshot(authorised_get(
        &format!("/v1/vehicles/{}/drives", Uuid::new_v4()),
        &phone.bearer,
    )));
    tokio::time::sleep(Duration::from_millis(200)).await;
    let health = app.clone().oneshot(plain_get("/healthz")).await.unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the runtime was held for {:?}",
        started.elapsed()
    );
    assert!(
        !listing.is_finished() && !claiming.is_finished() && !history.is_finished(),
        "all three wait for the writer"
    );
    drop(commit);
    assert_eq!(listing.await.unwrap().unwrap().status(), StatusCode::OK);
    assert_eq!(claiming.await.unwrap().unwrap().status(), StatusCode::OK);
    assert_eq!(history.await.unwrap().unwrap().status(), StatusCode::NOT_FOUND);
}

/// A claim that may have been committed is always answered with its bearer,
/// however long it queued before and however long the writer kept it waiting. A
/// claim whose time runs out in the queue leaves the invitation as it was.
#[tokio::test(start_paused = true)]
async fn a_claim_never_spends_its_invitation_without_an_answer() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path()).expect("store");
    let state = AppState::new(store.clone(), false, true, true, None, None, None);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let now = current_epoch_ms().expect("clock");
    let invitation = store.create_pairing("phone", now - 1, i64::MAX).expect("invitation");
    let claim = serde_json::json!({"secret": invitation.secret(), "device_name": "phone"});
    let send = || {
        let request = claim_request(invitation.pairing_id, Body::from(claim.to_string()));
        tokio::spawn(app.clone().oneshot(request))
    };

    let held = Arc::clone(&state.pairing_claim_slots)
        .acquire_many_owned(MAX_IN_FLIGHT_PAIRING_CLAIMS as u32)
        .await
        .expect("every claim slot");
    let queued = send().await.unwrap().unwrap();
    assert_eq!(queued.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Most of the time goes in the queue, and the rest of it in the store call.
    let claiming = send();
    tokio::time::sleep(PAIRING_CLAIM_ADMISSION_TIMEOUT - Duration::from_secs(1)).await;
    let mut writer = store.open().expect("writer");
    let commit = writer
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .expect("hold the write lock");
    drop(held);
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
    tokio::time::advance(HTTP_HANDLER_TIMEOUT * 2).await;
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
    assert!(!claiming.is_finished(), "the claim waits for the writer");
    drop(commit);
    let claimed = claiming.await.unwrap().unwrap();
    assert_eq!(claimed.status(), StatusCode::OK);
    assert!(response_json(claimed).await["access_token"].is_string());
}

/// Claims that never send their body are bounded on their own and in time, so a
/// device that is not paired cannot lock the paired ones out.
#[tokio::test]
async fn unfinished_claims_leave_the_paired_routes_free() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path()).expect("store");
    let app = paired_router(store.clone(), &CursorKey::from_bytes([0x72; 32]));
    let phone = pair_phone(&store, "phone");
    let mut stalled: Vec<_> = (0..MAX_IN_FLIGHT_HTTP_REQUESTS)
        .map(|_| {
            let body = futures_util::stream::pending::<std::io::Result<Bytes>>();
            tokio::spawn(
                app.clone()
                    .oneshot(claim_request(Uuid::new_v4(), Body::from_stream(body))),
            )
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(100)).await;
    for request in [authorised_get("/v1/vehicles", &phone.bearer), plain_get("/healthz")] {
        let answered = tokio::time::timeout(Duration::from_secs(3), app.clone().oneshot(request))
            .await
            .expect("answered beside the unfinished claims")
            .unwrap();
        assert_eq!(answered.status(), StatusCode::OK);
    }
    // The claim's time limits are tokio timers: a paused clock runs to them.
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let first = stalled.remove(0).await.unwrap().unwrap();
    assert_eq!(first.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(started.elapsed() < Duration::from_secs(10), "a claim gives its slot back early");
    stalled.iter().for_each(tokio::task::JoinHandle::abort);
}

/// The head is loaded and its manifest signed once, however often and with
/// whatever unrelated commits between them a client asks; a head that may no
/// longer be served is refused by the next request.
#[tokio::test]
async fn repeated_changes_since_requests_share_one_loaded_head() {
    let head = bulk_head(2, 1);
    let phone = pair_phone(&head.store, "phone");
    let signing = ManifestSigning::from_cursor_key(&head.key);
    let admission = head
        .store
        .pending_physical_v3_control_admission_for_vehicle(head.vehicle_id)
        .expect("head lookup")
        .expect("served head");
    let manifest_sha256 =
        Sha256Digest::of_bytes(&signing.signed_physical_manifest_document(&admission).unwrap());
    let state = AppState::new(
        head.store.clone(),
        false,
        true,
        true,
        Some(signing),
        Some(head.key.clone()),
        None,
    );
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let ask = || {
        let body = serde_json::json!({
            "source": {
                "installation_id": admission.installation_id, "account_id": admission.account_id,
                "vehicle_id": admission.vehicle_id, "generation": admission.manifest.generation,
                "selected_car_id": admission.selected_car_id,
            },
            "base_receipt_id": admission.receipt_id,
            "base_manifest_id": admission.snapshot_id.to_string(),
            "base_manifest_sha256": manifest_sha256.to_string(),
            "base_manifest_schema": "2.2",
            "from_sequence": admission.head_sequence,
            "schema_version_range": {"minimum": "2.2", "maximum": "2.2"},
            "accepted_changed_set_formats": [hub_sync_v1::PHYSICAL_DELTA_FORMAT],
        });
        let request = Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{}/sync/changes-since", head.vehicle_id))
            .header(header::AUTHORIZATION, format!("Bearer {}", phone.bearer))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let app = app.clone();
        async move { app.oneshot(request).await.unwrap() }
    };
    let write = |sql: &str| {
        head.store.open().expect("catalogue").execute(sql, []).expect("write");
    };
    for round in 0..3 {
        write(&format!("INSERT INTO hub_metadata(key, value) VALUES ('test_commit_{round}', '1')"));
        let answer = ask().await;
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(response_json(answer).await["kind"], "no_op");
    }
    assert_eq!(state.control_heads.loads.load(Ordering::SeqCst), 1);

    write("UPDATE pending_physical_v3_admissions SET serve_state = 'blocked_rotation'");
    assert_eq!(ask().await.status(), StatusCode::SERVICE_UNAVAILABLE);
    write("UPDATE pending_physical_v3_admissions SET serve_state = 'public_first'");
    assert_eq!(ask().await.status(), StatusCode::OK);
}
