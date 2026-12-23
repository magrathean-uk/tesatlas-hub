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

/// A paired 1.5 App against one published head with the live overlay bound.
struct LiveApp {
    temp: tempfile::TempDir,
    store: HubStore,
    key: CursorKey,
    bearer: String,
    receipt_id: String,
    app: Router,
    overlay: LiveOverlay,
    overlay_dir: std::path::PathBuf,
    vehicle_id: uuid::Uuid,
    request: Box<dyn Fn(u64) -> Request<Body> + Send>,
}

impl LiveApp {
    async fn bound() -> Self {
        let temp = crate::private_tempdir().expect("private test root");
        let store = HubStore::initialize(temp.path().join("store")).expect("store");
        let key = CursorKey::from_bytes([0x5f; 32]);
        let now = current_epoch_ms().expect("clock");
        let gate = store.try_acquire_publication_gate().expect("gate");
        let (binding, candidate) = crate::sync::physical_fragments::tests::
            public_admission_candidate_fixture_for_source_and_sequence(
                &temp.path().join("head"), &store, &key, 1, "pausing", 1);
        let head = store.stage_pending_physical_v3_admission(&gate, candidate).expect("head");
        drop(gate);
        let vehicle_id = binding.vehicle_id;
        let invitation = store.create_pairing("pausing", now - 1, i64::MAX).expect("invite");
        let access = store
            .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
            .expect("paired access");
        let bearer = access.access_token.as_bearer().to_string();
        let app = paired_router(store.clone(), &key);
        let signing = ManifestSigning::from_cursor_key(&key);
        let live_sha = Sha256Digest::of_bytes(&signing.signed_physical_manifest_document_live(&head).expect("live manifest"));
        let source = serde_json::json!({"installation_id":binding.installation_id,"account_id":binding.account_id,
            "vehicle_id":vehicle_id,"generation":binding.generation,"selected_car_id":binding.selected_car_id});
        let (receipt_id, manifest_id, sequence) = (head.receipt_id.clone(), head.snapshot_id.to_string(), head.head_sequence);
        let (phone, first_receipt) = (bearer.clone(), receipt_id.clone());
        let request = Box::new(move |base_live_sequence: u64| {
            let payload = serde_json::json!({
                "source": source,
                "base_receipt_id":receipt_id,"base_manifest_id":manifest_id,
                "base_manifest_sha256":live_sha.to_string(),"base_manifest_schema":"2.2",
                "from_sequence":sequence,"base_live_sequence":base_live_sequence,
                "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
                "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
            });
            Request::builder()
                .method("POST")
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap()
        });
        let overlay_dir = temp.path().join("overlay");
        let overlay = LiveOverlay::open(&overlay_dir).expect("overlay");
        crate::runtime::live_overlay::install(overlay.clone());
        let bound = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
        assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
        Self {
            temp,
            store,
            key,
            bearer: phone,
            receipt_id: first_receipt,
            app,
            overlay,
            overlay_dir,
            vehicle_id,
            request,
        }
    }

    fn sql(&self, statement: &str) {
        rusqlite::Connection::open(self.overlay_dir.join("live.sqlite"))
            .unwrap()
            .execute(statement, [self.vehicle_id.to_string()])
            .unwrap();
    }

    async fn status(&self, base_live_sequence: u64) -> StatusCode {
        self.app.clone().oneshot((self.request)(base_live_sequence)).await.unwrap().status()
    }
}

/// A regression found while a fold for a change a step cannot carry waits
/// is still the rotation that pauses live service: every App waits for the
/// new head, not only the one that regressed (profile 1.5.0: every request
/// for the head to serve is answered the same way meanwhile).
#[tokio::test]
async fn a_regression_after_a_pending_head_root_edit_pauses_every_app() {
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let live = LiveApp::bound().await;
    live.sql("UPDATE live_heads SET rotation_reason = 'head_root_edit' WHERE vehicle_id = ?1");
    assert_eq!(live.status(0).await, StatusCode::OK, "a pending head-root edit keeps the head served");
    // An App holds a live position the store lost (a lost journal tail).
    live.sql("UPDATE live_heads SET high_water = 1 WHERE vehicle_id = ?1");
    assert_eq!(live.status(1).await, StatusCode::SERVICE_UNAVAILABLE, "the regressed App waits");
    assert_eq!(live.status(0).await, StatusCode::SERVICE_UNAVAILABLE, "and so does every other App");
}

/// A stored reason this build does not know (written by another build)
/// pauses: live service fails closed.
#[tokio::test]
async fn an_unknown_rotation_reason_pauses_live_service() {
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let live = LiveApp::bound().await;
    live.sql("UPDATE live_heads SET rotation_reason = 'a_reason_from_a_later_build' WHERE vehicle_id = ?1");
    assert_eq!(live.status(0).await, StatusCode::SERVICE_UNAVAILABLE);
}

/// A device that was handed a step's receipt just before a fold still fetches
/// its pack: the fold empties the journal, not the grace. A restart ends every
/// download, so the next start removes the file.
#[tokio::test]
async fn a_step_pack_stays_fetchable_after_the_fold_that_retired_it() {
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let live = LiveApp::bound().await;
    let now = current_epoch_ms().expect("clock");
    let update = crate::db::SyncMutation {
        vehicle_id: live.vehicle_id,
        revision: 1,
        entity: "update".to_owned(),
        entity_id: 901,
        car_id: live.store.v2_projection_binding(live.vehicle_id).expect("binding").selected_car_id,
        operation: "upsert".to_owned(),
        payload_json: serde_json::json!({
            "id": 901,
            "car_id": live.store.v2_projection_binding(live.vehicle_id).expect("binding").selected_car_id,
            "start_date_ms": now - 7_200_000, "end_date_ms": now - 3_600_000, "version": "2026.44",
        })
        .to_string(),
    };
    assert!(matches!(
        live.overlay.apply_for_test(live.vehicle_id, &[update]),
        crate::sync::physical_live::ApplyOutcome::Applied { .. }
    ));
    let published = live
        .overlay
        .catch_up(&live.store, &live.key, live.vehicle_id, &NoRoutes, now)
        .await
        .expect("catch-up");
    assert!(matches!(published, CatchUp::Serving { steps: 1, live_sequence: 1 }), "{published:?}");
    let step = live.app.clone().oneshot((live.request)(0)).await.unwrap();
    assert_eq!(step.status(), StatusCode::OK);
    let step = response_json(step).await;
    let digest: Sha256Digest = step["chunks"][0]["pack"]["sha256"].as_str().unwrap().parse().unwrap();

    // A rebuild publishes the next head, and the overlay folds onto it.
    let gate = live.store.try_acquire_publication_gate().expect("gate");
    let (_, candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &live.temp.path().join("next"), &live.store, &live.key, 1, "pausing", 2);
    live.store
        .rotate_pending_physical_v3_admission_at(&gate, candidate, now)
        .expect("next head");
    live.store
        .activate_pending_physical_v3_rotation_at(&gate, live.vehicle_id, &live.receipt_id, now)
        .expect("public head");
    drop(gate);
    let folded = live
        .overlay
        .catch_up(&live.store, &live.key, live.vehicle_id, &NoRoutes, now)
        .await
        .expect("catch-up");
    assert!(matches!(folded, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{folded:?}");

    let fetch = pack_delivery::authorised_get(&pack_delivery::pack_path(digest), &live.bearer);
    let pack = live.app.clone().oneshot(fetch).await.unwrap();
    assert_eq!(pack.status(), StatusCode::OK, "the promised download can still finish");
    let bytes = pack.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(Sha256Digest::of_bytes(&bytes), digest);

    let file = live.overlay_dir.join("packs/sha256").join(format!("{digest}.sqlite.zst"));
    assert!(file.exists());
    let reopened = LiveOverlay::open(&live.overlay_dir).expect("overlay");
    assert!(!file.exists());
    assert!(reopened.pack(digest).expect("pack lookup").is_none());
}
