// SPDX-License-Identifier: AGPL-3.0-only

// Shared across test binaries; each uses a different subset.
#[allow(dead_code, unused_imports)]
#[path = "interop/seed.rs"]
mod seed;

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use serde_json::Value;
#[cfg(feature = "interop-fixture")]
use tesatlas_hub::server::paired_router;
use tesatlas_hub::{db::HubStore, server::paired_router_at};
use tower::ServiceExt;

#[cfg(feature = "interop-fixture")]
#[tokio::test]
async fn dynamic_fixture_vehicle_retires_and_returns_with_stable_signed_state() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("dynamic-vehicle");
    let prepared = seed::prepare(&root, 18443).unwrap();
    let exposed = seed::expose_dynamic_vehicle(&root).unwrap();
    assert_eq!(exposed.status, "exposed");
    assert_eq!(
        exposed.vehicle_id.to_string(),
        "33333333-3333-4333-8333-333333333333"
    );
    let key = tesatlas_hub::legacy_owner_credentials::load_or_create_cursor_key(&root.join("hub"))
        .unwrap();
    let store = HubStore::initialize(root.join("hub")).unwrap();
    assert_eq!(store.published_vehicles().unwrap().len(), 3);
    let signed_before = tesatlas_hub::updates_delivery::schema_22_signed_artifacts(
        &store,
        exposed.vehicle_id,
        &key,
    )
    .unwrap();
    let manifest: tesatlas_hub::protocol::SyncManifest =
        serde_json::from_slice(&signed_before.0).unwrap();
    let digest = manifest.chunks[0].sha256;

    let invitation: Value =
        serde_json::from_slice(&std::fs::read(&prepared.invitation_path).unwrap()).unwrap();
    let app = paired_router(store.clone(), &key);
    let claim = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/v1/pairings/{}/claim",
                    invitation["pairing_id"].as_str().unwrap()
                ))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "secret": invitation["secret"],
                        "device_name": "dynamic-fixture-test"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(claim.status(), 200);
    let claim: Value =
        serde_json::from_slice(&claim.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let token = claim["access_token"].as_str().unwrap();
    // The device is paired while the vehicle is active, so it is granted it:
    // the grant is what keeps the retired vehicle's packs authorized below.
    assert_eq!(
        get(&app, "/v1/vehicles", token).await["vehicles"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    let retired = seed::retire_dynamic_vehicle(&root).unwrap();
    assert_eq!(retired.status, "retired");
    assert_eq!(
        seed::retire_dynamic_vehicle(&root).unwrap().status,
        "already-retired"
    );
    let restarted = HubStore::initialize(root.join("hub")).unwrap();
    assert!(!restarted.vehicle_is_active(exposed.vehicle_id).unwrap());
    assert_eq!(restarted.published_vehicles().unwrap().len(), 2);
    assert_eq!(
        tesatlas_hub::updates_delivery::schema_22_signed_artifacts(
            &restarted,
            exposed.vehicle_id,
            &key,
        )
        .unwrap(),
        signed_before
    );

    assert_eq!(
        get(&app, "/v1/vehicles", token).await["vehicles"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for route in [
        format!("/v1/vehicles/{}/current", exposed.vehicle_id),
        format!("/v1/vehicles/{}/drives", exposed.vehicle_id),
        format!("/v1/vehicles/{}/sync/manifest", exposed.vehicle_id),
        format!("/v1/vehicles/{}/sync/noop", exposed.vehicle_id),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(route)
                    .header("authorization", format!("Bearer {token}"))
                    .header("x-teslatlas-supported-schemas", "2.2")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 404);
    }
    let pack = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{digest}.sqlite.zst"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        pack.status(),
        200,
        "digest-addressed pack remains authorized"
    );
    // A device paired while the vehicle is retired is never granted it, so
    // the retired vehicle's pack is not authorized to that device.
    let now_ms = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let late_invitation = restarted
        .create_pairing("late device", now_ms - 1, now_ms + 60_000)
        .unwrap();
    let late_access = restarted
        .claim_pairing(
            late_invitation.pairing_id,
            late_invitation.secret(),
            "late-device-test",
            now_ms,
        )
        .unwrap();
    let late_pack = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{digest}.sqlite.zst"))
                .header(
                    "authorization",
                    format!("Bearer {}", late_access.access_token.as_bearer()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(late_pack.status(), 404);

    let restored = seed::restore_dynamic_vehicle(&root).unwrap();
    assert_eq!(restored.status, "restored");
    assert_eq!(restored.vehicle_id, exposed.vehicle_id);
    let restarted = HubStore::initialize(root.join("hub")).unwrap();
    assert!(restarted.vehicle_is_active(exposed.vehicle_id).unwrap());
    assert_eq!(restarted.published_vehicles().unwrap().len(), 3);
    assert_eq!(
        tesatlas_hub::updates_delivery::schema_22_signed_artifacts(
            &restarted,
            exposed.vehicle_id,
            &key,
        )
        .unwrap(),
        signed_before
    );
    assert_eq!(
        seed::expose_dynamic_vehicle(&root).unwrap().status,
        "already-exposed"
    );
    for route in [
        format!("/v1/vehicles/{}/current", exposed.vehicle_id),
        format!("/v1/vehicles/{}/drives", exposed.vehicle_id),
        format!("/v1/vehicles/{}/sync/manifest", exposed.vehicle_id),
        format!("/v1/vehicles/{}/sync/noop", exposed.vehicle_id),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(route)
                    .header("authorization", format!("Bearer {token}"))
                    .header("x-teslatlas-supported-schemas", "2.2")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn standard_fixture_is_admitted_for_fixture_source_run_not_production() {
    use std::ffi::OsStr;
    use tesatlas_hub::{
        config::HubConfig,
        mac_serve_admission::{self, DevelopmentServeMode},
    };

    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("development-serve");
    let prepared = seed::prepare(&root, 21444).unwrap();
    let config = HubConfig::load(&prepared.config_path).unwrap();

    assert_eq!(
        mac_serve_admission::development_serve_mode(None, None).unwrap(),
        None
    );
    assert!(mac_serve_admission::development_serve_mode(Some(OsStr::new("true")), None).is_err());
    assert!(mac_serve_admission::preflight_hub_for_serve(&config, None).is_err());
    mac_serve_admission::preflight_hub_for_serve(&config, Some(DevelopmentServeMode::Fixture))
        .expect("standard fixture development Serve");
    mac_serve_admission::preflight_hub_for_serve(&config, Some(DevelopmentServeMode::Standalone))
        .expect("collector-disabled fixture is also a valid standalone source-run");

    let mut exposed = config.clone();
    exposed.bind = "0.0.0.0:21444".parse().unwrap();
    assert!(
        mac_serve_admission::preflight_hub_for_serve(&exposed, Some(DevelopmentServeMode::Fixture))
            .is_err()
    );

    let mut collecting = config.clone();
    collecting.collector.interval_seconds = 1;
    assert!(
        mac_serve_admission::preflight_hub_for_serve(
            &collecting,
            Some(DevelopmentServeMode::Fixture)
        )
        .is_err()
    );

    let mut plaintext = config.clone();
    plaintext.tls = None;
    assert!(
        mac_serve_admission::preflight_hub_for_serve(
            &plaintext,
            Some(DevelopmentServeMode::Fixture)
        )
        .is_err()
    );

    let empty_data = parent.path().join("empty-store");
    drop(HubStore::initialize(&empty_data).unwrap());
    let mut empty = config;
    empty.data_dir = empty_data;
    assert!(
        mac_serve_admission::preflight_hub_for_serve(&empty, Some(DevelopmentServeMode::Fixture))
            .is_err()
    );
    mac_serve_admission::preflight_hub_for_serve(&empty, Some(DevelopmentServeMode::Standalone))
        .expect("empty standalone source-run");
}

#[cfg(target_os = "macos")]
#[test]
fn only_a_fixture_source_run_reads_the_seeded_summary_clock() {
    use tesatlas_hub::mac_serve_admission::{DevelopmentServeMode, fixture_summary_now_ms};

    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("isolated");
    seed::prepare(&root, 18443).unwrap();
    let data_dir = root.join("hub");
    let marker = data_dir.join(tesatlas_hub::server::FIXTURE_SUMMARY_CLOCK_FILE);
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        format!("{}\n", seed::LATER_OBSERVED_AT_MS)
    );
    for (mode, expected) in [
        (
            Some(DevelopmentServeMode::Fixture),
            Some(seed::LATER_OBSERVED_AT_MS),
        ),
        (Some(DevelopmentServeMode::Standalone), None),
        (Some(DevelopmentServeMode::PrivateLan), None),
        (None, None),
    ] {
        assert_eq!(fixture_summary_now_ms(mode, &data_dir).unwrap(), expected);
    }
}

#[tokio::test]
async fn fixture_has_two_vehicles_and_three_exact_drive_pages() {
    let scenario: Value = serde_json::from_str(include_str!("interop/scenario.json")).unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("isolated");
    let prepared = seed::prepare(&root, 18443).unwrap();
    let store = HubStore::initialize(root.join("hub")).unwrap();
    let key = tesatlas_hub::legacy_owner_credentials::load_or_create_cursor_key(&root.join("hub"))
        .unwrap();
    // C6 R28 (c) measures class T freshness from the Hub's clock and the seeded
    // observations are fixed past times. The seed records the time its values
    // are measured at in the fixture directory; a Fixture-mode source run
    // (macOS) serves at it, so this router is pinned exactly as that Serve is.
    // Off macOS there is no source run; the pin is the seed's own constant.
    #[cfg(target_os = "macos")]
    let pin = tesatlas_hub::mac_serve_admission::fixture_summary_now_ms(
        Some(tesatlas_hub::mac_serve_admission::DevelopmentServeMode::Fixture),
        &root.join("hub"),
    )
    .unwrap()
    .expect("the seed records its summary clock");
    #[cfg(not(target_os = "macos"))]
    let pin = seed::LATER_OBSERVED_AT_MS;
    assert_eq!(pin, seed::LATER_OBSERVED_AT_MS);
    assert_eq!(
        std::fs::read_to_string(
            root.join("hub")
                .join(tesatlas_hub::server::FIXTURE_SUMMARY_CLOCK_FILE)
        )
        .unwrap(),
        format!("{pin}\n")
    );
    let app = paired_router_at(store, &key, Some(pin));
    let invitation: Value =
        serde_json::from_slice(&std::fs::read(&prepared.invitation_path).unwrap()).unwrap();
    let claim = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/v1/pairings/{}/claim",
                    invitation["pairing_id"].as_str().unwrap()
                ))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"secret":invitation["secret"],"device_name":"fixture-test"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(claim.status(), 200);
    let claim: Value =
        serde_json::from_slice(&claim.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let token = claim["access_token"].as_str().unwrap();
    let vehicles = get(&app, "/v1/vehicles", token).await;
    assert_eq!(vehicles["vehicles"], scenario["vehicles"]);
    let vehicle = "11111111-1111-4111-8111-111111111111";
    let current = get(&app, &format!("/v1/vehicles/{vehicle}/current"), token).await;
    for (field, expected) in scenario["current"].as_object().unwrap() {
        assert_eq!(&current[field], expected, "initial current field {field}");
    }
    assert_eq!(current["battery_level"], 0);
    assert_eq!(current["inside_temp"], 21.5);
    assert_eq!(current["outside_temp"], Value::Null);
    let empty = get(
        &app,
        "/v1/vehicles/22222222-2222-4222-8222-222222222222/current",
        token,
    )
    .await;
    assert_eq!(empty["observed_at_ms"], Value::Null);
    let page1 = get(
        &app,
        &format!("/v1/vehicles/{vehicle}/drives?limit=2"),
        token,
    )
    .await;
    assert_eq!(ids(&page1), vec![105, 104]);
    let page2 = get(
        &app,
        &format!(
            "/v1/vehicles/{vehicle}/drives?limit=2&cursor={}",
            page1["next_cursor"].as_str().unwrap()
        ),
        token,
    )
    .await;
    assert_eq!(ids(&page2), vec![103, 102]);
    let page3 = get(
        &app,
        &format!(
            "/v1/vehicles/{vehicle}/drives?limit=2&cursor={}",
            page2["next_cursor"].as_str().unwrap()
        ),
        token,
    )
    .await;
    assert_eq!(ids(&page3), vec![101]);
    assert_eq!(page3["next_cursor"], Value::Null);
    assert_eq!(page3["items"][0]["distance_km"], Value::Null);
    for page in [&page1, &page2, &page3] {
        for drive in page["items"].as_array().unwrap() {
            for (field, expected) in scenario["drives"][drive["id"].to_string()]
                .as_object()
                .unwrap()
            {
                assert_eq!(&drive[field], expected, "drive field {field}");
            }
        }
    }
    assert_eq!(
        page1["items"][0]["start_date_ms"],
        page1["items"][1]["start_date_ms"]
    );

    std::fs::write(
        root.join("scenario.json"),
        include_str!("interop/scenario.json"),
    )
    .unwrap();
    seed::advance(&root).unwrap();
    let updated = get(&app, &format!("/v1/vehicles/{vehicle}/current"), token).await;
    for (field, expected) in scenario["later_current"].as_object().unwrap() {
        assert_eq!(&updated[field], expected, "later current field {field}");
    }
    let receipt: Value =
        serde_json::from_slice(&std::fs::read(root.join("advance.json")).unwrap()).unwrap();
    assert_eq!(receipt["charge"], scenario["charge"]);
    assert!(
        seed::advance(&root).is_err(),
        "a later update is single use"
    );
    assert!(
        seed::prepare(&root, 18443).is_err(),
        "must never overwrite an existing fixture"
    );
}

#[test]
fn fixture_binds_a_selected_primary_vehicle_to_its_source() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("selected-primary-vehicle");
    let source_id = uuid::Uuid::parse_str("8c867580-27df-4e80-9a5f-c73f9864f805").unwrap();
    let vehicle_id = uuid::Uuid::parse_str("024c338a-decd-4196-976e-29fe11b1810e").unwrap();

    let prepared = seed::prepare_with_scenario_source_and_primary_vehicle(
        &root,
        18490,
        seed::FixtureScenario::B1,
        source_id,
        vehicle_id,
        "5YJ3E1EA7KF000002",
        10,
    )
    .unwrap();

    assert_eq!(prepared.source_id, source_id);
    assert_eq!(prepared.vehicle_ids[0], vehicle_id);
    let store = HubStore::initialize(root.join("hub")).unwrap();
    let connection = store.open().unwrap();
    let stored: (String, String, String) = connection
        .query_row(
            "SELECT source_id, vin, source_vehicle_key FROM vehicles WHERE vehicle_id = ?1",
            [vehicle_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(stored.0, source_id.to_string());
    assert_eq!(stored.1, "5YJ3E1EA7KF000002");
    assert_eq!(stored.2, "10");
    drop(connection);
    drop(store);

    // The default primary is this fixture's secondary. A stale scenario
    // must not change either car or consume the single update.
    let [primary, secondary] = prepared.vehicle_ids;
    let times = |vehicle| {
        HubStore::open_read_only(root.join("hub"))
            .unwrap()
            .current_observations_for_vehicle(vehicle)
            .unwrap()
            .into_iter()
            .map(|row| row.observed_at_ms)
            .max()
    };
    let mut scenario: Value = serde_json::from_str(include_str!("interop/scenario.json")).unwrap();
    let original = scenario["current"]["observed_at_ms"].as_i64();
    let later = scenario["later_current"]["observed_at_ms"].as_i64();
    let save = |value: &Value| {
        std::fs::write(root.join("scenario.json"), serde_json::to_vec(value).unwrap()).unwrap();
    };
    assert_eq!((times(primary), times(secondary)), (original, None));
    save(&scenario);
    assert!(seed::advance(&root).is_err());
    assert_eq!((times(primary), times(secondary)), (original, None));
    assert!(!root.join("advance.started").exists());

    scenario["vehicle_ids"] = serde_json::json!(prepared.vehicle_ids);
    save(&scenario);
    assert!(seed::advance(&root).is_err(), "charge still names the default car");
    assert_eq!((times(primary), times(secondary)), (original, None));
    assert!(!root.join("advance.started").exists());

    scenario["charge"]["car_id"] = 10.into();
    save(&scenario);
    seed::advance(&root).unwrap();
    assert_eq!((times(primary), times(secondary)), (later, None));
    let receipt: Value =
        serde_json::from_slice(&std::fs::read(root.join("advance.json")).unwrap()).unwrap();
    assert_eq!(receipt["charge"], scenario["charge"]);
    assert!(seed::advance(&root).is_err());
}

fn ids(page: &Value) -> Vec<i64> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_i64().unwrap())
        .collect()
}

async fn get(app: &axum::Router, route: &str, token: &str) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(route)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "route {route}");
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}
