// SPDX-License-Identifier: AGPL-3.0-only

// `/readyz` under B2 clarification 3: the body is exactly the supported 1.2.0
// shape whatever the collection attention, cadence or healthy detail say. Only
// the six service reasons ever reach HTTP. Synthetic data in temporary stores.

use super::*;
use crate::config::{CadenceRule, CadenceViolation, CollectorMode};
use crate::db::{
    CollectorAccountRow, CollectorAuthRow, CollectorGapInsert, CollectorRowsWrite,
    CollectorVehicleRow,  ReadinessContext,
};

const NOW_MS: i64 = 1_800_000_000_000;

/// A router over one state, and the state itself so a test can step the
/// readiness clock and drop the cache.
fn readiness_app(
    store: &HubStore,
    required: bool,
    mode: Option<CollectorMode>,
) -> (Router, AppState) {
    let mut state = AppState::new(
        store.clone(),
        required,
        false,
        false,
        None,
        None,
        Some(Sha256Digest::of_bytes(b"configuration digest")),
        None,
    );
    if let Some(mode) = mode {
        state = state.with_readiness_mode(mode);
    }
    (
        router_for_state(state.clone(), CorsPolicy::default()),
        state,
    )
}

fn drop_cache(state: &AppState) {
    *state.readiness_cache.lock().expect("cache") = None;
}

fn step_clock(state: &AppState, now_ms: i64) {
    state
        .readiness_test_now_ms
        .store(now_ms, std::sync::atomic::Ordering::SeqCst);
}

/// One `/readyz` request: status, headers and JSON body.
async fn ready_response(app: &Router) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("readyz response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
        .expect("readyz JSON");
    (status, headers, body)
}

#[tokio::test]
async fn recorder_freshness_uses_source_observations_without_changing_readiness_or_current_fields() {
    use crate::{
        config::ImportSourceMode,
        runtime::{
            history_refresh::HistoryRefreshSource,
            recorder_freshness::{RECORDER_STALE_AFTER_MS, RecorderFreshness, RecorderMonitor},
        },
        source_db_projection::{SourceDbOpenSession, SourceDbWatermark, SourceDbWatermarks},
    };
    use tracing_subscriber::{Layer, layer::SubscriberExt};

    #[derive(Clone, Default)]
    struct RecorderEvents(Arc<Mutex<Vec<tracing::Level>>>);

    impl<S: tracing::Subscriber> Layer<S> for RecorderEvents {
        fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
            if event.metadata().target() == "recorder.freshness" {
                self.0.lock().unwrap().push(*event.metadata().level());
            }
        }
    }

    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let source_key = "recorder-freshness";
    let imported = publish_history(
        &store,
        &CursorKey::from_bytes([54; 32]),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: source_key.to_owned(),
            scope: SourceDbImportScope::Selected(101),
            imported_at_ms: NOW_MS,
        },
        &SourceDbHistory {
            cars: vec![SourceDbCar {
                id: 101,
                eid: 101,
                vid: None,
                vin: None,
                name: None,
                model: None,
                trim_badging: None,
                marketing_name: None,
                exterior_color: None,
                wheel_type: None,
                spoiler_type: None,
                efficiency_wh_per_km: None,
                settings: Default::default(),
            }],
            drives: vec![],
            positions: vec![],
            charging_processes: vec![],
            charges: vec![],
            addresses: vec![],
            geofences: vec![],
            states: vec![],
            updates: vec![],
        },
    ).expect("publish the fixture history");
    let saved = HistoryRefreshSource {
        source_url: "postgresql://reader@127.0.0.1/source_fixture".to_owned(),
        source_key: source_key.to_owned(),
        vehicle_id: imported.vehicle_id,
        car_id: 101,
        password_file: temporary.path().join("source-password"),
    };
    let old = NOW_MS - RECORDER_STALE_AFTER_MS;
    store.seed_imported_open_session(
        imported.source_id, saved.vehicle_id, saved.car_id,
        &SourceDbOpenSession {
            car_id: saved.car_id,
            watermarks: SourceDbWatermarks {
                positions: SourceDbWatermark { max_id: Some(100), max_timestamp_ms: Some(old) },
                ..Default::default()
            },
            ..Default::default()
        },
        NOW_MS,
    ).expect("import the source watermark");
    store.record_history_refresh_source(Some(&saved), NOW_MS).expect("save source");

    let mut config = local_plain_server_config(temporary.path().to_owned(), "127.0.0.1:0".parse().unwrap());
    config.import_source.mode = ImportSourceMode::HistoryOnly;
    let phone = pack_delivery::pair_phone(&store, "current reader");
    let legacy_state = AppState::new(store.clone(), false, true, false, None, None, None, None)
        .with_summary_now_ms(Some(NOW_MS + 1));
    let legacy_app = router_for_state(legacy_state.clone(), CorsPolicy::default());
    let state = legacy_state.with_history_only(true).with_recorder_source(&config);
    let app = router_for_state(state, CorsPolicy::default());
    let reading = |now| {
        serde_json::to_value(RecorderFreshness::for_config(&store, &config, now).expect("recorder")).unwrap()
    };
    let boundary = reading(NOW_MS);
    assert_eq!(boundary["recorderLastWroteMs"], old);
    assert_eq!(boundary["recorderStale"], false, "the threshold itself is fresh");

    let (status, _, ready) = ready_response(&app).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ready, serde_json::json!({"status": "ready"}));
    let stale = reading(NOW_MS + 1);
    assert_eq!(stale, serde_json::json!({
        "recorderLastWroteMs": old,
        "recorderStale": true,
        "recorderStatusReason": "no_new_data",
    }));
    let uri = format!("/v1/vehicles/{}/current", saved.vehicle_id);
    assert_eq!(b3_c6_c1::get_bytes(&app, &uri).await.0, StatusCode::UNAUTHORIZED);
    let request = || pack_delivery::authorised_get(&uri, &phone.bearer);
    let current = app.clone().oneshot(request()).await.unwrap();
    let legacy = legacy_app.oneshot(request()).await.unwrap();
    assert_eq!(current.status(), StatusCode::OK);
    assert_eq!(current.status(), legacy.status());
    let mut current = response_json(current).await;
    for key in ["recorderLastWroteMs", "recorderStale", "recorderStatusReason"] {
        assert_eq!(current.as_object_mut().unwrap().remove(key).as_ref(), stale.get(key));
    }
    assert_eq!(current, response_json(legacy).await);

    let events = RecorderEvents::default();
    let mut monitor = RecorderMonitor::default();
    let observe = |monitor: &mut RecorderMonitor| {
        let reading = RecorderFreshness::for_config(&store, &config, NOW_MS + 1).expect("recorder");
        tracing::subscriber::with_default(tracing_subscriber::registry().with(events.clone()), || {
            monitor.observe(reading);
            monitor.observe(reading);
        });
    };
    observe(&mut monitor);
    assert_eq!(*events.0.lock().unwrap(), [tracing::Level::INFO]);

    // The tail reader saw a write while the read model had nothing to publish.
    store.record_source_recorder_observation(saved.vehicle_id, &saved.source_key, NOW_MS)
        .expect("record fresh source evidence");
    assert_eq!(ready_response(&app).await.2, ready);
    assert_eq!(reading(NOW_MS + 1), serde_json::json!({
        "recorderLastWroteMs": NOW_MS,
        "recorderStale": false,
        "recorderStatusReason": null,
    }));
    observe(&mut monitor);
    assert_eq!(*events.0.lock().unwrap(), [tracing::Level::INFO, tracing::Level::INFO]);
}

#[test]
fn recorder_freshness_always_on_uses_only_its_own_stored_samples() {
    use crate::{
        config::CollectionMode,
        db::IMPORT_SOURCE_KIND,
        runtime::recorder_freshness::RECORDER_STALE_AFTER_MS,
    };
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let mut config = local_plain_server_config(temporary.path().to_owned(), "127.0.0.1:0".parse().unwrap());
    let external = store.register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "outside"), NOW_MS)
        .expect("external source");
    let imported = store.register_vehicle(&VehicleDescriptor::new(external.source_id, "123"), NOW_MS)
        .expect("imported vehicle");
    store.record_source_db_current(&ObservationInput {
        source_id: external.source_id,
        vehicle_id: imported.vehicle_id,
        observed_at_ms: NOW_MS,
        payload: serde_json::json!({"record_type": "source_db_position_v1", "battery_level": 50}),
    }, NOW_MS + 1).expect("external current sample");
    let own = store.register_source(&SourceDescriptor::new("owner_api_compat", "local_installation_v1"), NOW_MS)
        .expect("Hub collector");
    let collected = store.register_vehicle(&VehicleDescriptor::new(own.source_id, "456"), NOW_MS)
        .expect("collected vehicle");
    let old = NOW_MS - RECORDER_STALE_AFTER_MS - 1;
    store.append_observation(&ObservationInput {
        source_id: own.source_id,
        vehicle_id: collected.vehicle_id,
        observed_at_ms: old,
        payload: serde_json::json!({"record_type": "owner_api_vehicle_data_v1", "source_vehicle_state": "online"}),
    }, NOW_MS).expect("Hub collector sample");

    for (mode, last, stale) in [(CollectionMode::Windows, NOW_MS, false), (CollectionMode::AlwaysOn, old, true)] {
        config.collector.mode = mode;
        let reading = crate::runtime::recorder_freshness::RecorderFreshness::for_config(&store, &config, NOW_MS)
            .expect("recorder");
        let fields = serde_json::to_value(reading).unwrap();
        assert_eq!(fields["recorderLastWroteMs"], last);
        assert_eq!(fields["recorderStale"], stale);
        if stale {
            assert_eq!(fields["recorderStatusReason"], "recorder_stale");
        }
    }
    for (kind, at) in [("owner_api_discovery_v1", NOW_MS - 1), ("fleet_api_discovery_v1", NOW_MS)] {
        store.append_observation(&ObservationInput {
            source_id: own.source_id,
            vehicle_id: collected.vehicle_id,
            observed_at_ms: at,
            payload: serde_json::json!({"record_type": kind, "state": "asleep"}),
        }, NOW_MS).expect("discovery poll");
        let reading = crate::runtime::recorder_freshness::RecorderFreshness::for_config(&store, &config, NOW_MS)
            .expect("recorder");
        assert_eq!(serde_json::to_value(reading).unwrap(), serde_json::json!({
            "recorderLastWroteMs": at,
            "recorderStale": false,
            "recorderStatusReason": null,
        }));
    }
}

#[test]
fn recorder_freshness_keeps_the_hub_clock_across_history_only_restarts() {
    use crate::{
        config::{CollectionMode, ImportSourceMode},
        runtime::recorder_freshness::RecorderFreshness,
        db::IMPORT_SOURCE_KIND,
        source_db_projection::{SourceDbOpenSession, SourceDbWatermark, SourceDbWatermarks},
    };
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let mut config = local_plain_server_config(temporary.path().to_owned(), "127.0.0.1:0".parse().unwrap());
    config.import_source.mode = ImportSourceMode::HistoryOnly;
    let source = store.register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "recorder"), NOW_MS)
        .expect("source");
    let vehicle = store.register_vehicle(&VehicleDescriptor::new(source.source_id, "1"), NOW_MS)
        .expect("vehicle");
    let take_over = NOW_MS - 30 * 24 * 3_600_000;
    store.seed_imported_open_session(source.source_id, vehicle.vehicle_id, 1, &SourceDbOpenSession {
        car_id: 1,
        watermarks: SourceDbWatermarks {
            positions: SourceDbWatermark { max_id: Some(1), max_timestamp_ms: Some(take_over) },
            ..Default::default()
        },
        ..Default::default()
    }, NOW_MS).expect("source watermark");
    let own = store.register_source(&SourceDescriptor::new("owner_api_compat", "local_installation_v1"), NOW_MS)
        .expect("Hub collector");
    let collected = store.register_vehicle(&VehicleDescriptor::new(own.source_id, "456"), NOW_MS)
        .expect("collected vehicle");
    let night = NOW_MS - 600_000;
    store.append_observation(&ObservationInput {
        source_id: own.source_id,
        vehicle_id: collected.vehicle_id,
        observed_at_ms: night,
        payload: serde_json::json!({"record_type": "owner_api_vehicle_data_v1", "source_vehicle_state": "online"}),
    }, NOW_MS).expect("Hub collector sample");
    store.open().expect("open").execute(
        "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)",
        [crate::db::ALWAYS_ON_RECORDER_KEY, &take_over.to_string()],
    ).expect("always-on recorder mark");

    let reading = |config: &HubConfig, vehicle_id| {
        serde_json::to_value(RecorderFreshness::read(&store, config.into(), vehicle_id, NOW_MS).unwrap()).unwrap()
    };
    let day = reading(&config, None);
    assert_eq!(day["recorderLastWroteMs"], night);
    assert_eq!(day["recorderStale"], false);
    assert_eq!(day["recorderStatusReason"], serde_json::Value::Null);
    // The global status may combine two vehicles. A current read cannot.
    let imported = reading(&config, Some(vehicle.vehicle_id));
    assert_eq!(imported["recorderLastWroteMs"], take_over);
    assert_eq!(imported["recorderStatusReason"], "recorder_stale");
    assert_eq!(reading(&config, Some(collected.vehicle_id)), day);

    config.import_source.mode = ImportSourceMode::CollectorCapable;
    for mode in [CollectionMode::Windows, CollectionMode::AlwaysOn] {
        config.collector.mode = mode;
        assert_eq!(reading(&config, None), day);
    }
    store.record_source_recorder_observation(vehicle.vehicle_id, "recorder", NOW_MS)
        .expect("newer source evidence");
    assert_eq!(reading(&config, None)["recorderLastWroteMs"], NOW_MS);
    assert_eq!(reading(&config, Some(collected.vehicle_id)), day);
}

/// The supported 1.2.0 bodies and the headers every answer carries.
fn assert_strict_12(
    status: StatusCode,
    headers: &axum::http::HeaderMap,
    body: &serde_json::Value,
    expected_reason: Option<&str>,
) {
    let object = body.as_object().expect("object body");
    match expected_reason {
        None => {
            assert_eq!(status, StatusCode::OK);
            assert_eq!(*body, serde_json::json!({"status": "ready"}));
            assert_eq!(object.len(), 1, "no member beyond status: {body}");
        }
        Some(reason) => {
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(
                *body,
                serde_json::json!({"status": "not_ready", "reason": reason})
            );
            assert_eq!(
                object.len(),
                2,
                "no member beyond status and reason: {body}"
            );
        }
    }
    assert!(!object.contains_key("detail"));
    assert!(!object.contains_key("collectorCadenceError"));
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert!(headers.contains_key("x-teslatlas-native-process-id"));
    assert_eq!(
        headers[NATIVE_CONFIG_DIGEST_HEADER],
        Sha256Digest::of_bytes(b"configuration digest")
            .to_string()
            .as_str()
    );
}

fn account(mode: &str, state: &str, reason: &str) -> CollectorAccountRow {
    CollectorAccountRow {
        mode: mode.to_owned(),
        config_fingerprint: "a".repeat(64),
        state: state.to_owned(),
        reason_code: reason.to_owned(),
        since_ms: NOW_MS,
        rate_limited_until_ms: None,
        next_probe_ms: None,
        unreachable_until_ms: None,
        consecutive_unreachable: 0,
        inventory_unavailable: false,
    }
}

fn write_rows(store: &HubStore, write: &CollectorRowsWrite) {
    store
        .collector_write_transaction(
            |transaction| {
                let wrote = HubStore::write_collector_rows_in_transaction(transaction, write)?;
                Ok::<_, crate::db::StoreError>(((), wrote))
            },
            || Ok(()),
        )
        .expect("collector rows");
}

fn auth_row(state: &str, reason: Option<&str>, collecting: bool) -> CollectorAuthRow {
    CollectorAuthRow {
        state: state.to_owned(),
        reason: reason.map(str::to_owned),
        collecting,
        retry_at: None,
        stopped_generation: None,
        stopped_mode: None,
        fuse_consecutive: 0,
        fuse_generation: None,
        fuse_last_rejection_at: None,
        fuse_pause_until: None,
        fuse_rejected_access_digest: None,
        clock_skew: false,
    }
}

fn jwt(exp: i64) -> String {
    format!(
        "{}.{}.signature",
        STANDARD_NO_PAD_URL.encode(br#"{"alg":"none"}"#),
        STANDARD_NO_PAD_URL.encode(format!(r#"{{"exp":{exp}}}"#))
    )
}

use base64::engine::general_purpose::URL_SAFE_NO_PAD as STANDARD_NO_PAD_URL;

/// A real pair with the given access token and schedule; returns its generation.
fn real_pair(
    directory: &std::path::Path,
    store: &HubStore,
    access: &str,
    schedule: Option<(i64, i64)>,
) -> Uuid {
    crate::auth::credential_vault::fixtures::replace_legacy_supplied_pair(store, directory, access, "refresh-0001", schedule).expect("real entry")
}

fn fault() -> CadenceViolation {
    CadenceViolation {
        key: "collector.request_timeout_seconds",
        value: 121,
        rule: CadenceRule::SecondsRange {
            minimum: 1,
            maximum: 120,
        },
    }
}

#[tokio::test]
async fn readyz_keeps_12_bodies_for_attention_and_service_failures() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let generation = real_pair(temporary.path(), &store, "access", None);
    let lease = store
        .acquire_supervised_collector_lease(NOW_MS)
        .expect("lease");
    let (app, state) = readiness_app(&store, true, Some(CollectorMode::Legacy));
    step_clock(&state, NOW_MS + 1_000);
    let check = |expected: Option<&'static str>| {
        let app = app.clone();
        let state = state.clone();
        async move {
            drop_cache(&state);
            let (status, headers, body) = ready_response(&app).await;
            assert_strict_12(status, &headers, &body, expected);
        }
    };

    // Healthy, then every C3 account stop (a zero cap is the same `cap_reached`
    // row), each an attention that never reaches the body.
    check(None).await;
    for (account_state, reason) in [
        ("owner_api_refused", "owner_api_refused"),
        ("provider_refused", "provider_forbidden"),
        ("fleet_access_refused", "fleet_access_refused"),
        ("billing_suspended", "billing_suspended"),
        ("cap_reached", "cap_zero"),
        ("config_error", "fleet_config"),
        ("account_locked", "account_locked"),
    ] {
        write_rows(
            &store,
            &CollectorRowsWrite {
                now_ms: NOW_MS,
                account: Some(account("legacy", account_state, reason)),
                ..CollectorRowsWrite::default()
            },
        );
        check(None).await;
    }
    // A stream audit failure, a paused car, an open outage and an unnotified
    // alert gap: healthy detail and attention, never body members.
    let vehicle = store
        .register_vehicle(
            &VehicleDescriptor::new(
                store
                    .register_source(
                        &SourceDescriptor::new("owner_api_compat", "local_installation_v1"),
                        NOW_MS,
                    )
                    .expect("source")
                    .source_id,
                "readiness-car",
            ),
            NOW_MS,
        )
        .expect("vehicle")
        .vehicle_id;
    write_rows(
        &store,
        &CollectorRowsWrite {
            now_ms: NOW_MS,
            account: Some(account("legacy", "collecting", "cap_warning")),
            vehicles: vec![CollectorVehicleRow {
                vehicle_id: vehicle,
                phase: "online".to_owned(),
                hold: "paused".to_owned(),
                reason_code: "stream_audit_failed".to_owned(),
                phase_since_ms: NOW_MS,
                suspended_until_ms: None,
                next_probe_ms: None,
                last_wake_read_at_ms: None,
            }],
            gap_inserts: vec![CollectorGapInsert {
                vehicle_id: None,
                kind: "tesla_unreachable".to_owned(),
                started_at_ms: NOW_MS,
                ended_at_ms: None,
                alert: true,
            }],
            ..CollectorRowsWrite::default()
        },
    );
    store.set_stream_audit_failed_cars(1);
    check(None).await;
    // The credential unit's attention states, every one of them.
    for row in [
        auth_row("observer_waiting", Some("token_expired"), false),
        auth_row("clock_invalid", None, false),
        auth_row("retrying", Some("network"), false),
        auth_row("configuration_error", Some("region_conflict"), false),
        CollectorAuthRow {
            stopped_generation: Some(generation),
            ..auth_row("sign_in_required", Some("refresh_token_rejected"), true)
        },
        CollectorAuthRow {
            stopped_mode: Some("legacy".to_owned()),
            ..auth_row("api_refused", Some("owner_api"), false)
        },
    ] {
        store.write_collector_auth_row(&row, NOW_MS).expect("row");
        check(None).await;
    }
    // Signed out is a service failure with its own reason.
    store
        .write_collector_auth_row(
            &CollectorAuthRow {
                stopped_generation: Some(generation),
                ..auth_row("signed_out", Some("access_token_rejected"), false)
            },
            NOW_MS,
        )
        .expect("row");
    check(Some("collector_auth_terminal")).await;
    // A stale lease beside every attention still reads stale.
    step_clock(&state, NOW_MS + SUPERVISED_COLLECTOR_LEASE_MS);
    check(Some("collector_stale")).await;
    step_clock(&state, NOW_MS + 1_000);
    // A terminal lease.
    store
        .heartbeat_supervised_collector_lease(
            lease,
            SupervisedCollectorState::AuthenticationTerminal,
            NOW_MS + 500,
        )
        .expect("terminal lease");
    check(Some("collector_auth_terminal")).await;
    store
        .write_collector_auth_row(&auth_row("ready", None, true), NOW_MS)
        .expect("row");
    store
        .heartbeat_supervised_collector_lease(lease, SupervisedCollectorState::Active, NOW_MS + 600)
        .expect("active lease");
    check(None).await;
    // No lease at all: absent, whatever the attention.
    store
        .release_supervised_collector_lease(lease)
        .expect("release");
    check(Some("collector_absent")).await;
    // A disabled collector demands no lease and reports no attention.
    let (disabled, disabled_state) = readiness_app(&store, false, Some(CollectorMode::Legacy));
    step_clock(&disabled_state, NOW_MS + 1_000);
    let (status, headers, body) = ready_response(&disabled).await;
    assert_strict_12(status, &headers, &body, None);
}

#[tokio::test]
async fn cadence_readyz_preserves_attention_details_and_service_reasons() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let generation = real_pair(temporary.path(), &store, "access", None);
    let (app, state) = readiness_app(&store, true, Some(CollectorMode::Legacy));
    step_clock(&state, NOW_MS + 1_000);
    // An Owner refusal and an unnotified alert gap beside the cadence fault.
    write_rows(
        &store,
        &CollectorRowsWrite {
            now_ms: NOW_MS,
            account: Some(account("legacy", "owner_api_refused", "owner_api_refused")),
            gap_inserts: vec![CollectorGapInsert {
                vehicle_id: None,
                kind: "hub_down".to_owned(),
                started_at_ms: NOW_MS - 100_000,
                ended_at_ms: Some(NOW_MS - 10_000),
                alert: true,
            }],
            ..CollectorRowsWrite::default()
        },
    );
    let view = |now_ms: i64| {
        store.collector_readiness_view(&ReadinessContext::configured(
            true,
            now_ms,
            CollectorMode::Legacy,
            Some(fault()),
        ))
    };
    let check = |expected: Option<&'static str>| {
        let app = app.clone();
        let state = state.clone();
        async move {
            drop_cache(&state);
            let (status, headers, body) = ready_response(&app).await;
            assert_strict_12(status, &headers, &body, expected);
        }
    };
    // Absent lease: the HTTP body says absent; the shared view has the cadence
    // first, the refusal behind it ignored, and the detail beside it.
    check(Some("collector_absent")).await;
    let absent = view(NOW_MS + 1_000);
    assert_eq!(
        absent.attention,
        Some(crate::db::CollectionAttentionCode::CollectorCadenceInvalid)
    );
    assert_eq!(absent.detail, ["collector_gap_unnotified"]);
    // A fresh wait lease is ready on the wire, the cadence is attention only.
    let lease = store
        .acquire_supervised_collector_lease(NOW_MS)
        .expect("lease");
    check(None).await;
    let fresh = view(NOW_MS + 1_000);
    assert_eq!(fresh.service, Ok(()));
    assert!(fresh.running);
    assert_eq!(
        fresh.attention,
        Some(crate::db::CollectionAttentionCode::CollectorCadenceInvalid)
    );
    // Stale, terminal and signed out keep their service reasons.
    step_clock(&state, NOW_MS + SUPERVISED_COLLECTOR_LEASE_MS);
    check(Some("collector_stale")).await;
    step_clock(&state, NOW_MS + 1_000);
    store
        .heartbeat_supervised_collector_lease(
            lease,
            SupervisedCollectorState::AuthenticationTerminal,
            NOW_MS + 500,
        )
        .expect("terminal lease");
    check(Some("collector_auth_terminal")).await;
    store
        .heartbeat_supervised_collector_lease(lease, SupervisedCollectorState::Active, NOW_MS + 600)
        .expect("active lease");
    store
        .write_collector_auth_row(
            &CollectorAuthRow {
                stopped_generation: Some(generation),
                ..auth_row("signed_out", Some("access_token_rejected"), false)
            },
            NOW_MS,
        )
        .expect("signed out");
    check(Some("collector_auth_terminal")).await;
    let signed_out = view(NOW_MS + 1_000);
    assert_eq!(
        signed_out.service.err().map(|failure| failure.code),
        Some(crate::db::ReadinessReasonCode::CollectorAuthTerminal)
    );
    assert_eq!(
        signed_out.attention,
        Some(crate::db::CollectionAttentionCode::CollectorCadenceInvalid),
        "the cadence is attention beside the signed-out service failure"
    );
    // The fault's own canonical text.
    assert_eq!(
        fault().to_string(),
        "collector setting collector.request_timeout_seconds = 121 must be between 1 and \
         120 seconds inclusive"
    );
}

#[tokio::test]
async fn cadence_readyz_disabled_has_no_operational_cadence_error() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    write_rows(
        &store,
        &CollectorRowsWrite {
            now_ms: NOW_MS,
            account: Some(account("legacy", "cap_reached", "cap_reached")),
            ..CollectorRowsWrite::default()
        },
    );
    // Disabled collection: no lease is demanded, the body is the healthy one,
    // and no attention or detail exists, even when a fault is supplied.
    let (disabled, state) = readiness_app(&store, false, Some(CollectorMode::Legacy));
    step_clock(&state, NOW_MS + 1_000);
    let (status, headers, body) = ready_response(&disabled).await;
    assert_strict_12(status, &headers, &body, None);
    let disabled_view = store.collector_readiness_view(&ReadinessContext::configured(
        false,
        NOW_MS + 1_000,
        CollectorMode::Legacy,
        Some(fault()),
    ));
    assert_eq!(disabled_view.attention, None);
    assert!(disabled_view.detail.is_empty());
    assert!(!disabled_view.running);
    // `/readyz` is never given a cadence (the production context sets none), so
    // a Fleet-mode context and a corrected Legacy context alike carry no cadence
    // fault: the attention is the C3 stop, never the cadence. The cadence
    // itself is proven where it is derived, in the doctor test
    // `cadence_doctor_describes_inactive_settings_without_attention`.
    for context in [
        ReadinessContext::configured(true, NOW_MS + 1_000, CollectorMode::FleetPolling, None),
        ReadinessContext::configured(true, NOW_MS + 1_000, CollectorMode::Legacy, None),
    ] {
        let view = store.collector_readiness_view(&context);
        assert_eq!(
            view.attention,
            Some(crate::db::CollectionAttentionCode::CollectorCapReached)
        );
    }
    // The HTTP service checks of a required collector are unchanged by it.
    let (required, required_state) = readiness_app(&store, true, Some(CollectorMode::FleetPolling));
    step_clock(&required_state, NOW_MS + 1_000);
    let (status, headers, body) = ready_response(&required).await;
    assert_strict_12(status, &headers, &body, Some("collector_absent"));
}

#[tokio::test]
async fn cadence_readyz_does_not_cache_readiness_past_token_usability() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let usable_until: i64 = 1_800_000_100;
    let generation = real_pair(
        temporary.path(),
        &store,
        &jwt(usable_until + 1_300),
        Some((usable_until, usable_until - 500)),
    );
    // A lease that is fresh across the whole probe, so only the token can change.
    store
        .acquire_supervised_collector_lease(usable_until * 1_000 - 10_000)
        .expect("lease");
    store
        .write_collector_auth_row(
            &CollectorAuthRow {
                stopped_generation: Some(generation),
                ..auth_row("sign_in_required", Some("refresh_token_rejected"), true)
            },
            NOW_MS,
        )
        .expect("row");
    let before = {
        let connection = store.open().expect("catalogue");
        let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
        (
            count("SELECT COUNT(*) FROM outbound_request_receipts"),
            count("SELECT updated_at_ms FROM collector_auth_state"),
        )
    };
    let (app, state) = readiness_app(&store, true, Some(CollectorMode::Legacy));
    // Warm the cache with a 200 one millisecond before the bound.
    step_clock(&state, usable_until * 1_000 - 1);
    let (status, headers, body) = ready_response(&app).await;
    assert_strict_12(status, &headers, &body, None);
    // Still inside the ordinary one-second TTL, the clock reaches the bound: the
    // cache is not served, the answer is terminal, and later is too.
    step_clock(&state, usable_until * 1_000);
    let (status, headers, body) = ready_response(&app).await;
    assert_strict_12(status, &headers, &body, Some("collector_auth_terminal"));
    step_clock(&state, usable_until * 1_000 + 250);
    let (status, headers, body) = ready_response(&app).await;
    assert_strict_12(status, &headers, &body, Some("collector_auth_terminal"));
    // Nothing was exchanged or written by the answers.
    let connection = store.open().expect("catalogue");
    let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        (
            count("SELECT COUNT(*) FROM outbound_request_receipts"),
            count("SELECT updated_at_ms FROM collector_auth_state"),
        ),
        before
    );
    assert_eq!(
        store.load_collector_auth_row().unwrap().unwrap().state,
        "sign_in_required"
    );
}

#[tokio::test]
async fn fleet_unresolved_refresh_is_attention_not_service_failure() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    // A real encrypted Fleet pair with the collection scopes, under a real key:
    // its pair, key, generation, claims and scopes are independently valid.
    const SCOPED_ACCESS: &str = "e30.eyJzY3AiOlsib3BlbmlkIiwidmVoaWNsZV9kZXZpY2VfZGF0YSIsInZlaGljbGVfbG9jYXRpb24iLCJ2ZWhpY2xlX2NtZHMiLCJ2ZWhpY2xlX2NoYXJnaW5nX2NtZHMiXX0.sig";
    crate::legacy_owner_credentials::load_or_create_cursor_key(temporary.path())
        .expect("cursor key");
    crate::auth::credential_vault::fixtures::seed_fleet_setup_credentials(
        &store,
        temporary.path(),
        &crate::fleet_credentials::FleetSetupCredentials::new(
            SCOPED_ACCESS.to_owned(),
            "fleet-refresh".to_owned(),
            "fleet-client".to_owned(),
            crate::fleet_api::FleetRegion::EuropeMiddleEastAndAfrica,
            28_800,
        )
        .expect("credentials"),
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000),
    )
    .expect("persist pair");
    crate::auth::credential_vault::fixtures::validate_fixture_fleet_credentials(&store, temporary.path()).expect("admitted fixture integrity and scopes");
    let vault = crate::auth::credential_vault::fixtures::open_fixture_vault(store.clone(), temporary.path());
    let generation = vault.stored_generation(crate::auth::credential_envelope::CredentialSlot::FleetApi).expect("fixture generation").expect("pair");
    vault.begin_refresh(crate::auth::credential_envelope::CredentialSlot::FleetApi, generation).expect("unresolved refresh");
    // The read-only inspection proves headers and the unresolved state. The
    // admitted fixture above proved the independent integrity and scopes.
    let inspection =
        crate::fleet_credentials::inspect_stored_fleet_credentials(&store, temporary.path())
            .expect("read-only headers and refresh state");
    assert!(inspection.unresolved_refresh);
    write_rows(
        &store,
        &CollectorRowsWrite {
            now_ms: NOW_MS,
            account: Some(account("fleet_polling", "collecting", "collecting")),
            ..CollectorRowsWrite::default()
        },
    );
    store
        .acquire_supervised_collector_lease(NOW_MS)
        .expect("lease");
    let (app, state) = readiness_app(&store, true, Some(CollectorMode::FleetPolling));
    step_clock(&state, NOW_MS + 1_000);
    let (status, headers, body) = ready_response(&app).await;
    assert_strict_12(status, &headers, &body, None);
    let view = store.collector_readiness_view(&ReadinessContext::configured(
        true,
        NOW_MS + 1_000,
        CollectorMode::FleetPolling,
        None,
    ));
    assert_eq!(
        view.attention,
        Some(crate::db::CollectionAttentionCode::CollectorFleetRefreshOutcomeUnknown)
    );
    assert!(view.detail.is_empty(), "no duplicate healthy detail");
}

/// The credential part is read with the service part, at most once a second: on
/// a Mac it starts a process, and the route needs no bearer.
#[tokio::test]
async fn quick_readyz_requests_share_one_credential_read() {
    let temporary = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temporary.path()).expect("store");
    let (app, state) = readiness_app(&store, false, Some(CollectorMode::Legacy));
    let (first, _, first_body) = ready_response(&app).await;
    let (second, _, second_body) = ready_response(&app).await;
    assert_eq!((first, first_body), (second, second_body));
    assert_eq!(state.credential_reads.load(Ordering::SeqCst), 1);
    drop_cache(&state);
    ready_response(&app).await;
    assert_eq!(state.credential_reads.load(Ordering::SeqCst), 2);
}

/// A history-only Hub with nothing imported is `ready` on the wire (the body
/// keeps the closed hub-http-v1 shape) but says so in `x-teslatlas-history`;
/// importing a vehicle flips it, and no other Hub sends the header.
#[cfg(unix)]
#[tokio::test]
async fn history_only_readyz_reports_no_history_in_a_header_only() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (plain_app, _) = readiness_app(&store, false, None);
    let (_, headers, _) = ready_response(&plain_app).await;
    assert!(!headers.contains_key("x-teslatlas-history"), "only a history-only Hub sends it");

    let (_, state) = readiness_app(&store, false, None);
    let state = state.with_history_only(true);
    let app = router_for_state(state.clone(), CorsPolicy::default());
    let (status, headers, body) = ready_response(&app).await;
    assert_strict_12(status, &headers, &body, None);
    assert_eq!(headers["x-teslatlas-history"], "no_history");

    let vehicle = Uuid::from_u128(0xd2);
    seed_active_vehicle_identity(&store, Uuid::from_u128(0xd1), vehicle);
    mark_vehicle_published(&store, vehicle);
    drop_cache(&state);
    // The fixture publishes a vehicle without packs, so only the header is
    // asserted here; the status is the service check's own business.
    let (_, headers, _) = ready_response(&app).await;
    assert_eq!(headers["x-teslatlas-history"], "present");
}
