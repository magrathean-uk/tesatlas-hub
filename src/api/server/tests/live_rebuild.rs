// SPDX-License-Identifier: AGPL-3.0-only

//! A history rebuild leaves the published head served: a paired App that
//! asks while the rebuild runs gets the head's manifest and a signed answer
//! for its changes-since, never a bare 503.

use super::hub_sync::{LIVE_SLOT_TURN, NoRoutes, UninstallLiveOverlay};
use super::*;
use crate::runtime::{
    history_rebuild::{FoldCause, HistoryRebuilder, OverlayState, RebuildPolicy, RebuildRun},
    live_overlay::{CatchUp, LiveOverlay},
};

#[tokio::test]
async fn a_running_rebuild_keeps_serving_the_published_head_to_paired_apps() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x5e; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding, candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("head"), &store, &key, 1, "rebuild", 1);
    let head = store.stage_pending_physical_v3_admission(&gate, candidate).expect("head");
    drop(gate);
    let vehicle_id = binding.vehicle_id;
    let invitation = store.create_pairing("rebuild", now - 1, i64::MAX).expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
        .expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let signing = ManifestSigning::from_cursor_key(&key);
    let live_manifest = signing.signed_physical_manifest_document_live(&head).expect("live manifest");
    let live_sha = Sha256Digest::of_bytes(&live_manifest);
    let head_sha = Sha256Digest::of_bytes(&signing.signed_physical_manifest_document(&head).expect("manifest"));
    let source = serde_json::json!({"installation_id":binding.installation_id,"account_id":binding.account_id,
        "vehicle_id":vehicle_id,"generation":binding.generation,"selected_car_id":binding.selected_car_id});
    let get_manifest = || {
        Request::builder()
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(SYNC_PROFILE_HEADER, hub_sync_v1::HUB_SYNC_PROFILE_15)
            .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
            .body(Body::empty())
            .unwrap()
    };
    let post = |payload: serde_json::Value| {
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&payload).unwrap()))
            .unwrap()
    };
    // The App's request (hub-sync 1.5): its stored head at a live position.
    let live = |base_live_sequence: u64| {
        post(serde_json::json!({
            "source": source,
            "base_receipt_id":head.receipt_id,"base_manifest_id":head.snapshot_id.to_string(),
            "base_manifest_sha256":live_sha.to_string(),"base_manifest_schema":"2.2",
            "from_sequence":head.head_sequence,"base_live_sequence":base_live_sequence,
            "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
            "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
        }))
    };
    // A 1.4 reader of the physical head.
    let physical = || {
        post(serde_json::json!({
            "source": source,
            "base_receipt_id":head.receipt_id,"base_manifest_id":head.snapshot_id.to_string(),
            "base_manifest_sha256":head_sha.to_string(),"base_manifest_schema":"2.2",
            "from_sequence":head.head_sequence,
            "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
            "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
        }))
    };

    let signed = |response: Response| async {
        let raw = response.into_body().collect().await.unwrap().to_bytes();
        assert!(signing.verifies_control_document(&raw), "a signed control answer");
        serde_json::from_slice::<serde_json::Value>(&raw).unwrap()
    };

    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let overlay_dir = temp.path().join("overlay");
    let overlay = LiveOverlay::open(&overlay_dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let bound = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
    let live_heads = || rusqlite::Connection::open(overlay_dir.join("live.sqlite")).unwrap();

    // The recorder edited a drive the head holds (a step cannot carry it):
    // the refresh asks for a fold, and the fold is a full rebuild.
    live_heads()
        .execute("UPDATE live_heads SET rotation_reason = 'head_root_edit' WHERE vehicle_id = ?1", [vehicle_id.to_string()])
        .unwrap();
    let fold = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert_eq!(fold, CatchUp::Fold(FoldCause::UnpublishableChange));
    let policy = RebuildPolicy { enabled: true, interval: Duration::from_secs(30 * 60), parallel_copy_lanes: 2 };
    let rebuilder = Arc::new(HistoryRebuilder::new(store.clone(), policy, move || now));
    let stop = tokio_util::sync::CancellationToken::new();
    let (started, running) = tokio::sync::oneshot::channel();
    let rebuild = {
        let (rebuilder, stop) = (Arc::clone(&rebuilder), stop.clone());
        tokio::spawn(async move {
            rebuilder
                .catch_up_sync_packs(fold.overlay_state(), false, &stop, move |_, token| async move {
                    let _ = started.send(());
                    token.cancelled().await;
                    RebuildRun::Interrupted
                })
                .await
        })
    };
    running.await.expect("the rebuild started");
    assert!(store.history_rebuild_state().expect("rebuild state").running.is_some(), "a rebuild is running");
    assert_eq!(fold.overlay_state(), OverlayState::FoldRequired(FoldCause::UnpublishableChange));

    // While it runs, the App reads the published head: its manifest...
    let manifest = app.clone().oneshot(get_manifest()).await.unwrap();
    assert_eq!(manifest.status(), StatusCode::OK);
    assert_eq!(manifest.into_body().collect().await.unwrap().to_bytes().as_ref(), live_manifest.as_slice());
    // ...a signed no-op for its live position, not a bare 503...
    let noop = app.clone().oneshot(live(0)).await.unwrap();
    assert_eq!(noop.status(), StatusCode::OK, "the published head stays served during the rebuild");
    let noop = signed(noop).await;
    assert_eq!(noop["kind"], "no_op");
    assert_eq!(noop["base_receipt_id"], head.receipt_id);
    assert_eq!(noop["live_sequence"], 0);
    // ...and a 1.4 reader its signed no-op.
    let noop = app.clone().oneshot(physical()).await.unwrap();
    assert_eq!(noop.status(), StatusCode::OK);
    assert_eq!(signed(noop).await["kind"], "no_op");
    // A live position the Hub never signed is still unknown.
    let ahead = app.clone().oneshot(live(1)).await.unwrap();
    assert_eq!(ahead.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // A regression is the rotation the profile pauses live service for: an
    // App above the position the Hub holds, and every App after it, waits
    // for the new head.
    let regression_dir = temp.path().join("overlay-regression");
    let regressed = LiveOverlay::open(&regression_dir).expect("overlay");
    crate::runtime::live_overlay::install(regressed.clone());
    let bound = regressed.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
    rusqlite::Connection::open(regression_dir.join("live.sqlite"))
        .unwrap()
        .execute("UPDATE live_heads SET high_water = 1 WHERE vehicle_id = ?1", [vehicle_id.to_string()])
        .unwrap();
    let paused = app.clone().oneshot(live(1)).await.unwrap();
    assert_eq!(paused.status(), StatusCode::SERVICE_UNAVAILABLE, "a regression pauses");
    let paused = app.clone().oneshot(live(0)).await.unwrap();
    assert_eq!(paused.status(), StatusCode::SERVICE_UNAVAILABLE, "until the head rotates");

    stop.cancel();
    rebuild.await.expect("rebuild task");
}
