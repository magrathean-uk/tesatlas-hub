// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

fn assert_hub_sync_signature(value: &serde_json::Value, cursor_key: &CursorKey) {
    let signature = value["signature"].as_object().expect("signature object");
    let mut payload = value.clone();
    payload
        .as_object_mut()
        .expect("signed document")
        .remove("signature");
    let canonical = serde_jcs::to_vec(&payload).expect("canonical signed payload");
    assert_eq!(
        signature["signed_payload_sha256"],
        Sha256Digest::of_bytes(&canonical).to_string()
    );
    let expected = ManifestSigning::from_cursor_key(cursor_key);
    assert_eq!(signature["key_id"], expected.key_id());
    let verifying_key_bytes: [u8; 32] = hex::decode(expected.verifying_key_hex())
        .expect("verifying key hex")
        .try_into()
        .expect("32-byte verifying key");
    let verifying_key = VerifyingKey::from_bytes(&verifying_key_bytes).expect("verifying key");
    let signature_bytes = STANDARD
        .decode(signature["signature"].as_str().expect("signature base64"))
        .expect("decode signature");
    let signature = Signature::from_slice(&signature_bytes).expect("64-byte signature");
    verifying_key
        .verify_strict(&canonical, &signature)
        .expect("hub-sync JCS signature");
}

fn assert_hub_sync_signature_rejects(value: &serde_json::Value, cursor_key: &CursorKey) {
    let signature = value["signature"].as_object().expect("signature object");
    let mut payload = value.clone();
    payload
        .as_object_mut()
        .expect("signed document")
        .remove("signature");
    let canonical = serde_jcs::to_vec(&payload).expect("canonical signed payload");
    let signing = ManifestSigning::from_cursor_key(cursor_key);
    let verifying_key_bytes: [u8; 32] = hex::decode(signing.verifying_key_hex())
        .expect("verifying key hex")
        .try_into()
        .expect("32-byte verifying key");
    let verifying_key = VerifyingKey::from_bytes(&verifying_key_bytes).expect("verifying key");
    let signature_bytes = STANDARD
        .decode(signature["signature"].as_str().expect("signature base64"))
        .expect("decode signature");
    let signature = Signature::from_slice(&signature_bytes).expect("64-byte signature");
    assert!(verifying_key.verify_strict(&canonical, &signature).is_err());
}

fn hub_sync_protocol_fixture(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("protocol/profiles/hub-sync-v1/1.3.0/examples")
        .join(name);
    serde_json::from_slice(&fs::read(path).expect("read hub-sync Protocol fixture"))
        .expect("parse hub-sync Protocol fixture")
}

#[tokio::test]
async fn hub_sync_14_serves_immediate_physical_delta_and_keeps_13_rebase() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x14; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding,first_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("first"),&store,&key,1,"profile14",1);
    let first = store
        .stage_pending_physical_v3_admission(&gate, first_candidate)
        .expect("first head");
    let (_,second_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("second"),&store,&key,2,"profile14",2);
    let second_preview = crate::db::physical_v3_admission_from_manifest(
        &second_candidate.manifest,
        binding.selected_car_id,
    )
    .expect("second identity");
    let delta = crate::import::source_db::physical_delta_pack::prepare_changed_set(
        &first,
        &second_preview,
        &binding,
        &key,
        Sha256Digest::of_bytes(b"synthetic target raw"),
        store.packs_dir(),
        0,
    )
    .expect("bounded changed set");
    let second = store
        .rotate_pending_physical_v3_admission_with_delta_at(
            &gate,
            second_candidate,
            Some(delta),
            now,
        )
        .expect("atomic rotation");
    store
        .activate_pending_physical_v3_rotation_at(&gate, binding.vehicle_id, &first.receipt_id, now)
        .expect("public successor");
    drop(gate);
    let invitation = store
        .create_pairing("profile14", now - 1, i64::MAX)
        .expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
        .expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let route = format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id);
    let get_manifest = |profile: &'static str| {
        Request::builder()
            .uri(&route)
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(SYNC_PROFILE_HEADER, profile)
            .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
            .body(Body::empty())
            .unwrap()
    };
    let legacy = app
        .clone()
        .oneshot(get_manifest(HUB_SYNC_PROFILE_ID))
        .await
        .unwrap();
    assert_eq!(legacy.status(), StatusCode::OK);
    let legacy_raw = legacy.into_body().collect().await.unwrap().to_bytes();
    let selected = app
        .clone()
        .oneshot(get_manifest(hub_sync_v1::HUB_SYNC_PROFILE_14))
        .await
        .unwrap();
    assert_eq!(selected.status(), StatusCode::OK);
    let selected_raw = selected.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        legacy_raw, selected_raw,
        "1.4 bootstrap reuses exact 1.3 physical manifest"
    );
    let signing = ManifestSigning::from_cursor_key(&key);
    assert_eq!(
        selected_raw.as_ref(),
        signing.signed_physical_manifest_document(&second).unwrap()
    );
    let first_sha =
        Sha256Digest::of_bytes(&signing.signed_physical_manifest_document(&first).unwrap());
    let request14 = serde_json::json!({
        "source": {"installation_id":binding.installation_id,"account_id":binding.account_id,
            "vehicle_id":binding.vehicle_id,"generation":binding.generation,
            "selected_car_id":binding.selected_car_id},
        "base_receipt_id":first.receipt_id,"base_manifest_id":first.snapshot_id.to_string(),
        "base_manifest_sha256":first_sha.to_string(),"base_manifest_schema":"2.2",
        "from_sequence":first.head_sequence,
        "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
        "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
    });
    let changes_route = format!("/v1/vehicles/{}/sync/changes-since", binding.vehicle_id);
    let post = |payload: serde_json::Value| {
        Request::builder()
            .method("POST")
            .uri(&changes_route)
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&payload).unwrap()))
            .unwrap()
    };
    let mut decimal = request14.clone();
    decimal["from_sequence"] = serde_json::json!(first.head_sequence as f64);
    assert_eq!(
        app.clone().oneshot(post(decimal)).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let changed = app.clone().oneshot(post(request14.clone())).await.unwrap();
    assert_eq!(changed.status(), StatusCode::OK);
    let changed = response_json(changed).await;
    assert_eq!(changed["kind"], "physical_changed_set");
    assert_eq!(changed["target"]["receipt_id"], second.receipt_id);
    assert_hub_sync_signature(&changed, &key);
    let digest: Sha256Digest = changed["chunks"][0]["pack"]["sha256"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let pack = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{digest}.sqlite.zst"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pack.status(), StatusCode::OK);
    assert_eq!(
        pack.headers()[header::CONTENT_TYPE],
        "application/vnd.teslatlas.physical-delta+sqlite+zstd;version=1"
    );
    let bytes = pack.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(Sha256Digest::of_bytes(&bytes), digest);
    let mut noop14 = request14.clone();
    noop14["base_receipt_id"] = second.receipt_id.clone().into();
    noop14["base_manifest_id"] = second.snapshot_id.to_string().into();
    noop14["base_manifest_sha256"] = Sha256Digest::of_bytes(&selected_raw).to_string().into();
    noop14["from_sequence"] = second.head_sequence.into();
    let noop = app.clone().oneshot(post(noop14)).await.unwrap();
    assert_eq!(noop.status(), StatusCode::OK);
    assert_eq!(response_json(noop).await["kind"], "no_op");
    let request13 = serde_json::json!({
        "base_receipt_id":first.receipt_id,"base_manifest_schema":"2.2",
        "from_sequence":first.head_sequence,
        "schema_version_range":{"minimum":"2.2","maximum":"2.2"}});
    let legacy_rebase = app.clone().oneshot(post(request13)).await.unwrap();
    assert_eq!(legacy_rebase.status(), StatusCode::CONFLICT);
    let legacy_rebase = response_json(legacy_rebase).await;
    assert_eq!(legacy_rebase["kind"], "rebase_required");
    assert!(legacy_rebase.get("requested_base").is_none());

    // A later full head remains reachable to both surviving checkpoints, but
    // only its immediate predecessor is eligible for an optional delta.
    let gate = store.try_acquire_publication_gate().expect("third gate");
    let (_, third_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("third"), &store, &key, 3, "profile14", 3);
    let third = store
        .rotate_pending_physical_v3_admission_at(&gate, third_candidate, now + 1)
        .expect("full successor without delta");
    store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            binding.vehicle_id,
            &second.receipt_id,
            now + 1,
        )
        .expect("third public head");
    drop(gate);
    for (base, request) in [
        (&first, request14),
        (&second, {
            serde_json::json!({
                "source": {"installation_id":binding.installation_id,"account_id":binding.account_id,
                    "vehicle_id":binding.vehicle_id,"generation":binding.generation,
                    "selected_car_id":binding.selected_car_id},
                "base_receipt_id":second.receipt_id,"base_manifest_id":second.snapshot_id.to_string(),
                "base_manifest_sha256":Sha256Digest::of_bytes(&selected_raw).to_string(),
                "base_manifest_schema":"2.2","from_sequence":second.head_sequence,
                "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
                "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
            })
        }),
    ] {
        let mut alias = request.clone();
        alias["accepted_changed_set_formats"] =
            serde_json::json!(["tesatlas-physical-v3-delta-v1"]);
        let response = app.clone().oneshot(post(request)).await.unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let response = response_json(response).await;
        let renamed = app.clone().oneshot(post(alias)).await.unwrap();
        assert_eq!(renamed.status(), StatusCode::CONFLICT);
        let renamed = response_json(renamed).await;
        assert_hub_sync_signature(&renamed, &key);
        assert_eq!(renamed["retry_request"], response["retry_request"]);
        assert_eq!(
            response["retry_request"]["accepted_changed_set_formats"],
            serde_json::json!([hub_sync_v1::PHYSICAL_DELTA_FORMAT])
        );
        assert_eq!(response["kind"], "rebase_required");
        assert_eq!(response["requested_base"]["receipt_id"], base.receipt_id);
        assert_eq!(response["replacement"]["receipt_id"], third.receipt_id);
        assert_eq!(
            response["retry_request"]["base_receipt_id"],
            third.receipt_id
        );
        assert_hub_sync_signature(&response, &key);
    }
}

#[tokio::test]
async fn hub_sync_bootstrap_manifest_is_signed_and_resumes_with_one_changed_pack() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([88; 32]);
    let (vehicle_id, base_digest, _) = seed_v2_lineage(&store, &cursor_key);
    let delta = append_v2_delta_fixture(
        &store,
        &cursor_key,
        vehicle_id,
        b"bootstrap-compatible-delta-pack",
    );
    let lineage = store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage lookup")
        .expect("published lineage");
    let base_pack = &lineage.base.packs[0];
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("hub sync bootstrap", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store, &cursor_key);

    let unauthenticated = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/vehicles/not-a-uuid/sync/manifest")
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("unauthenticated bootstrap response");
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    assert!(
        unauthenticated
            .into_body()
            .collect()
            .await
            .expect("unauthenticated bootstrap body")
            .to_bytes()
            .is_empty()
    );

    for name in [
        "bootstrap-profile-selector-invalid.json",
        "bootstrap-profile-selector-missing-schema.json",
        "bootstrap-profile-selector-invalid-schema.json",
        "bootstrap-profile-selector-duplicate.json",
        "bootstrap-profile-selector-duplicate-schema.json",
    ] {
        let fixture = hub_sync_protocol_fixture(name);
        let mut request = Request::builder()
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
        for header in fixture["request"]["headers"]
            .as_array()
            .expect("selector fixture headers")
        {
            request = request.header(
                header["name"].as_str().expect("selector header name"),
                header["value"].as_str().expect("selector header value"),
            );
        }
        let response = app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .expect("invalid selector response");
        assert_eq!(
            response.status().as_u16(),
            fixture["expected_response"]["status"]
                .as_u64()
                .and_then(|status| u16::try_from(status).ok())
                .expect("selector fixture status"),
            "{name}"
        );
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            fixture["expected_response"]["headers"]["cache_control"]
                .as_str()
                .expect("selector cache-control"),
            "{name}"
        );
        assert!(
            response.headers().get(MANIFEST_SIGNATURE_HEADER).is_none(),
            "{name}"
        );
        assert!(
            response
                .into_body()
                .collect()
                .await
                .expect("invalid selector body")
                .to_bytes()
                .is_empty(),
            "{name}"
        );
    }

    let legacy = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("legacy manifest response");
    assert_eq!(legacy.status(), StatusCode::OK);
    let legacy = response_json(legacy).await;
    assert!(legacy.get("protocol").is_some());
    assert!(legacy.get("receipt_id").is_none());

    let bootstrap = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("hub-sync bootstrap response");
    assert_eq!(bootstrap.status(), StatusCode::OK);
    assert!(bootstrap.headers().get(MANIFEST_SIGNATURE_HEADER).is_none());
    let bootstrap = response_json(bootstrap).await;
    assert_eq!(
        bootstrap["manifest_id"],
        lineage.base.snapshot_id.to_string()
    );
    assert_eq!(bootstrap["receipt_id"], base_digest.to_string());
    assert_eq!(bootstrap["vehicle_id"], vehicle_id.to_string());
    assert_eq!(bootstrap["kind"], "snapshot");
    assert_eq!(bootstrap["schema_version"], "2.1");
    assert_eq!(bootstrap["sequence"], lineage.base.sequence);
    assert_eq!(
        bootstrap["pack"]["object_name"],
        format!("{}.sqlite.zst", base_pack.sha256)
    );
    assert_eq!(bootstrap["pack"]["sha256"], base_pack.sha256.to_string());
    assert_eq!(
        bootstrap["pack"]["compressed_bytes"],
        base_pack.compressed_bytes
    );
    assert_hub_sync_signature(&bootstrap, &cursor_key);
    let fixture: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/protocol/profiles/hub-sync-v1/1.3.0/examples/schema-2-1-single-pack-manifest.json"
    )))
    .expect("schema 2.1 Protocol fixture");
    let mut expected = fixture["manifest"].clone();
    expected["manifest_id"] = bootstrap["manifest_id"].clone();
    expected["receipt_id"] = bootstrap["receipt_id"].clone();
    expected["vehicle_id"] = bootstrap["vehicle_id"].clone();
    expected["sequence"] = bootstrap["sequence"].clone();
    expected["pack"] = bootstrap["pack"].clone();
    expected["signature"] = bootstrap["signature"].clone();
    assert_eq!(bootstrap, expected);

    let changed_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "base_receipt_id": bootstrap["receipt_id"],
                        "base_manifest_schema": bootstrap["schema_version"],
                        "from_sequence": bootstrap["sequence"],
                        "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                    }))
                    .expect("changes-since request"),
                ))
                .unwrap(),
        )
        .await
        .expect("changed-set response");
    assert_eq!(changed_response.status(), StatusCode::OK);
    let changed = response_json(changed_response).await;
    assert_eq!(changed["receipt_id"], delta.chain_digest.to_string());
    assert_eq!(changed["to_sequence"], delta.to_sequence);
    assert_eq!(changed["pack"]["sha256"], delta.pack.sha256.to_string());
    assert_hub_sync_signature(&changed, &cursor_key);

    let noop = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "base_receipt_id": changed["receipt_id"],
                        "base_manifest_schema": changed["manifest_schema"],
                        "from_sequence": changed["to_sequence"],
                        "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                    }))
                    .expect("no-op request"),
                ))
                .unwrap(),
        )
        .await
        .expect("no-op response");
    assert_eq!(noop.status(), StatusCode::OK);
    let noop = response_json(noop).await;
    assert_eq!(noop["kind"], "no_op");
    assert_eq!(noop["base_receipt_id"], delta.chain_digest.to_string());
    assert_eq!(noop["sequence"], delta.to_sequence);
    assert_hub_sync_signature(&noop, &cursor_key);
}

#[tokio::test]
async fn hub_sync_physical_bootstrap_serves_513_chunks_and_continues_with_noop() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let cursor_key = CursorKey::from_bytes([93; 32]);
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, candidate) =
        crate::sync::physical_fragments::tests::public_admission_candidate_fixture(
            &temp.path().join("primary"),
            &store,
            &cursor_key,
            513,
        );
    let admission = store
        .stage_pending_physical_v3_admission(&gate, candidate)
        .expect("primary physical admission");
    let (other_binding, other_candidate) =
        crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source(
            &temp.path().join("secondary"),
            &store,
            &cursor_key,
            1,
            "physical-v3-other-vehicle",
        );
    store
        .stage_pending_physical_v3_admission(&gate, other_candidate)
        .expect("secondary physical admission");
    drop(gate);

    assert_eq!(admission.chunk_count, 513);
    assert!(
        store
            .manifest_for_vehicle(binding.vehicle_id)
            .expect("generic manifest lookup")
            .is_none()
    );
    for pack in &admission.manifest.chunks {
        assert!((1..=16 * 1024 * 1024).contains(&pack.compressed_bytes));
        assert!(
            store
                .pack_for_digest(pack.sha256)
                .expect("generic pack lookup")
                .is_none()
        );
    }

    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("physical 1.3 bootstrap", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store.clone(), &cursor_key);

    let legacy = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("legacy bootstrap response");
    assert_eq!(legacy.status(), StatusCode::NOT_FOUND);

    let bootstrap = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("physical bootstrap response");
    assert_eq!(bootstrap.status(), StatusCode::OK);
    let bootstrap_raw = bootstrap
        .into_body()
        .collect()
        .await
        .expect("physical bootstrap body")
        .to_bytes();
    assert!(bootstrap_raw.len() <= MAX_SYNC_CONTROL_RESPONSE_BYTES);
    let bootstrap: serde_json::Value =
        serde_json::from_slice(&bootstrap_raw).expect("physical bootstrap JSON");
    assert_eq!(bootstrap["manifest_id"], admission.snapshot_id.to_string());
    assert_eq!(bootstrap["receipt_id"], admission.receipt_id);
    assert_eq!(bootstrap["vehicle_id"], binding.vehicle_id.to_string());
    assert_eq!(bootstrap["kind"], "snapshot");
    assert_eq!(bootstrap["schema_version"], "2.2");
    assert_eq!(bootstrap["sequence"], admission.head_sequence);
    let chunks = bootstrap["chunks"].as_array().expect("physical chunks");
    assert_eq!(chunks.len(), 513);
    for (index, (chunk, pack)) in chunks.iter().zip(&admission.manifest.chunks).enumerate() {
        assert_eq!(chunk["chunk_index"], index as u64);
        assert_eq!(chunk["pack"]["sha256"], pack.sha256.to_string());
        assert_eq!(chunk["pack"]["compressed_bytes"], pack.compressed_bytes);
        assert_eq!(
            chunk["pack"]["object_name"],
            format!("{}.sqlite.zst", pack.sha256)
        );
    }
    let fixture = hub_sync_protocol_fixture("schema-2-2-multi-chunk-manifest.json");
    assert_eq!(
        bootstrap
            .as_object()
            .expect("bootstrap object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        fixture["manifest"]
            .as_object()
            .expect("fixture manifest")
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_hub_sync_signature(&bootstrap, &cursor_key);
    assert_hub_sync_signature_rejects(&bootstrap, &CursorKey::from_bytes([94; 32]));

    let first = &admission.manifest.chunks[0];
    let first_name = format!("{}.sqlite.zst", first.sha256);
    let unauthorized = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{first_name}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("unauthorized physical pack response");
    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
    assert!(
        unauthorized
            .into_body()
            .collect()
            .await
            .expect("unauthorized physical pack body")
            .to_bytes()
            .is_empty()
    );

    let first_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{first_name}"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("physical pack response");
    assert_eq!(first_response.status(), StatusCode::OK);
    assert_eq!(
        first_response
            .headers()
            .get(header::ETAG)
            .unwrap()
            .to_str()
            .expect("physical pack ETag"),
        format!("\"{}\"", first.sha256)
    );
    assert_eq!(
        first_response
            .into_body()
            .collect()
            .await
            .expect("physical pack body")
            .to_bytes()
            .as_ref(),
        fs::read(store.packs_dir().join("sha256").join(&first_name))
            .expect("physical pack bytes")
            .as_slice()
    );

    let last = admission.manifest.chunks.last().expect("last chunk");
    let last_name = format!("{}.sqlite.zst", last.sha256);
    let last_bytes = fs::read(store.packs_dir().join("sha256").join(&last_name))
        .expect("last physical pack bytes");
    let ranged = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{last_name}"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::RANGE, "bytes=5-31")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("physical range response");
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        ranged
            .into_body()
            .collect()
            .await
            .expect("physical range body")
            .to_bytes()
            .as_ref(),
        &last_bytes[5..=31]
    );

    let changes_request = |vehicle_id, receipt_id: &str| {
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "base_receipt_id": receipt_id,
                    "base_manifest_schema": "2.2",
                    "from_sequence": admission.head_sequence,
                    "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                }))
                .expect("changes-since request"),
            ))
            .unwrap()
    };
    let noop = app
        .clone()
        .oneshot(changes_request(binding.vehicle_id, &admission.receipt_id))
        .await
        .expect("physical no-op response");
    assert_eq!(noop.status(), StatusCode::OK);
    let noop = response_json(noop).await;
    let fixture = hub_sync_protocol_fixture("sync-noop-signed.json");
    let mut expected = fixture["receipt"].clone();
    expected["vehicle_id"] = noop["vehicle_id"].clone();
    expected["base_receipt_id"] = noop["base_receipt_id"].clone();
    expected["sequence"] = noop["sequence"].clone();
    expected["signature"] = noop["signature"].clone();
    assert_eq!(noop, expected);
    assert_hub_sync_signature(&noop, &cursor_key);

    for (vehicle_id, receipt) in [
        (binding.vehicle_id, "pv3_unknown_receipt"),
        (other_binding.vehicle_id, admission.receipt_id.as_str()),
    ] {
        let unknown = app
            .clone()
            .oneshot(changes_request(vehicle_id, receipt))
            .await
            .expect("unknown physical receipt response");
        assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(unknown.headers().get(MANIFEST_SIGNATURE_HEADER).is_none());
        let unknown = response_json(unknown).await;
        assert_eq!(
            unknown,
            hub_sync_protocol_fixture("changes-since-error-unknown-base-receipt.json")["response"]
                ["body"]
        );
    }

    let unsupported_schema = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/v1/vehicles/{}/sync/changes-since",
                    binding.vehicle_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "base_receipt_id": admission.receipt_id,
                        "base_manifest_schema": "2.3",
                        "from_sequence": admission.head_sequence,
                        "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                    }))
                    .expect("unsupported base schema request"),
                ))
                .unwrap(),
        )
        .await
        .expect("unsupported base schema response");
    assert_eq!(
        unsupported_schema.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        response_json(unsupported_schema).await,
        serde_json::json!({
            "code": "invalid_request",
            "message": "Request body does not match the changes-since schema."
        })
    );
}

#[tokio::test]
async fn prepared_receipt_route_requires_pairing_and_current_vehicle_head() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x55; 32]);
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, candidate) =
        crate::sync::physical_fragments::tests::public_admission_candidate_fixture(
            &temp.path().join("primary"),
            &store,
            &key,
            1,
        );
    let admission = store
        .stage_pending_physical_v3_admission(&gate, candidate)
        .expect("public physical head");
    drop(gate);
    let now_ms = current_epoch_ms().expect("pairing clock");
    // The route serves only a receipt that passes the current semantic and
    // signature checks, so the fixture must be genuinely signed by `key`.
    let (artifact_id, receipt) =
        crate::sync::prepared_map::insert_signed_month_fixture(&store, &key, &admission, now_ms, &"c".repeat(64));
    let invitation = store
        .create_pairing("prepared route", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let app = paired_router(store.clone(), &key);
    let path = format!(
        "/v1/vehicles/{}/sync/prepared-artefacts/{artifact_id}",
        binding.vehicle_id,
    );
    let unauthenticated = app
        .clone()
        .oneshot(Request::builder().uri(&path).body(Body::empty()).unwrap())
        .await
        .expect("unauthenticated response");
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    let authorized = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&path)
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", access.access_token.as_bearer()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("authorized response");
    assert_eq!(authorized.status(), StatusCode::OK);
    assert_eq!(
        authorized
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .as_ref(),
        receipt.as_slice()
    );
    let other_vehicle = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/v1/vehicles/{}/sync/prepared-artefacts/{artifact_id}",
                    Uuid::new_v4(),
                ))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", access.access_token.as_bearer()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("other vehicle response");
    assert_eq!(other_vehicle.status(), StatusCode::NOT_FOUND);
    let unknown_artifact = app
        .oneshot(
            Request::builder()
                .uri(format!("{path}0"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", access.access_token.as_bearer()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("unknown artifact response");
    assert_eq!(unknown_artifact.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn hub_sync_physical_rotation_stays_fail_closed_until_rebase_is_available() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let cursor_key = CursorKey::from_bytes([94; 32]);
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, first) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("first"),
            &store,
            &cursor_key,
            1,
            "physical-v3-admission",
            1,
        );
    let prior = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("first physical admission");
    let (_, second) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("second"),
            &store,
            &cursor_key,
            1,
            "physical-v3-admission",
            2,
        );
    let current = store
        .rotate_pending_physical_v3_admission_at(&gate, second, 1_000)
        .expect("rotated physical admission");
    drop(gate);

    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("blocked physical rotation", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store, &cursor_key);
    let bootstrap = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("blocked bootstrap response");
    assert_eq!(bootstrap.status(), StatusCode::SERVICE_UNAVAILABLE);
    for pack in prior
        .manifest
        .chunks
        .iter()
        .chain(current.manifest.chunks.iter())
    {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(&pack.relative_path)
                    .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("blocked pack response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn hub_sync_physical_retained_prior_rebases_to_the_promoted_successor() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let cursor_key = CursorKey::from_bytes([96; 32]);
    let retained_at_ms = current_epoch_ms().expect("retention clock");

    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, first) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("primary-first"),
            &store,
            &cursor_key,
            1,
            "physical-v3-rebase-primary",
            1,
        );
    let prior = store
        .stage_pending_physical_v3_admission(&gate, first)
        .expect("first physical admission");
    let (_, second) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("primary-second"),
            &store,
            &cursor_key,
            513,
            "physical-v3-rebase-primary",
            2,
        );
    let current = store
        .rotate_pending_physical_v3_admission_at(&gate, second, retained_at_ms)
        .expect("rotated physical admission");
    assert!(matches!(
        store.activate_pending_physical_v3_rotation_at(
            &gate,
            binding.vehicle_id,
            "pv3_unknown_retained_receipt",
            retained_at_ms,
        ),
        Err(crate::storage::db::StoreError::PhysicalV3AdmissionConflict)
    ));
    let activated = store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            binding.vehicle_id,
            &prior.receipt_id,
            retained_at_ms,
        )
        .expect("activate rotated physical admission");
    assert_eq!(activated, current);
    let second = current;
    let (_, third) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("primary-third"),
            &store,
            &cursor_key,
            2,
            "physical-v3-rebase-primary",
            3,
        );
    let current = store
        .rotate_pending_physical_v3_admission_at(&gate, third, retained_at_ms + 1)
        .expect("third physical admission");
    store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            binding.vehicle_id,
            &second.receipt_id,
            retained_at_ms + 1,
        )
        .expect("activate third physical admission");
    let third = current;
    let (_, fourth) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("primary-fourth"),
            &store,
            &cursor_key,
            2,
            "physical-v3-rebase-primary",
            4,
        );
    let current = store
        .rotate_pending_physical_v3_admission_at(&gate, fourth, retained_at_ms + 2)
        .expect("fourth physical admission");
    store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            binding.vehicle_id,
            &third.receipt_id,
            retained_at_ms + 2,
        )
        .expect("activate fourth physical admission");

    let (other_binding, other_first) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("other-first"),
            &store,
            &cursor_key,
            1,
            "physical-v3-rebase-other",
            1,
        );
    let other_prior = store
        .stage_pending_physical_v3_admission(&gate, other_first)
        .expect("other first admission");
    let (_, other_second) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("other-second"),
            &store,
            &cursor_key,
            1,
            "physical-v3-rebase-other",
            2,
        );
    store
        .rotate_pending_physical_v3_admission_at(&gate, other_second, retained_at_ms)
        .expect("other rotation");
    store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            other_binding.vehicle_id,
            &other_prior.receipt_id,
            retained_at_ms,
        )
        .expect("activate other rotation");

    let (expired_binding, expired_first) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("expired-first"),
            &store,
            &cursor_key,
            1,
            "physical-v3-rebase-expired",
            1,
        );
    let expired_prior = store
        .stage_pending_physical_v3_admission(&gate, expired_first)
        .expect("expired first admission");
    let (_, expired_second) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("expired-second"),
            &store,
            &cursor_key,
            1,
            "physical-v3-rebase-expired",
            2,
        );
    store
        .rotate_pending_physical_v3_admission_at(&gate, expired_second, 1)
        .expect("expired rotation");
    store
        .activate_pending_physical_v3_rotation_at(
            &gate,
            expired_binding.vehicle_id,
            &expired_prior.receipt_id,
            1,
        )
        .expect("activate before retained expiry");
    drop(gate);

    let invitation = store
        .create_pairing("physical rebase", retained_at_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            retained_at_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store.clone(), &cursor_key);
    let request = |vehicle_id: Uuid, receipt_id: &str, sequence: u64| {
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "base_receipt_id": receipt_id,
                    "base_manifest_schema": "2.2",
                    "from_sequence": sequence,
                    "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                }))
                .expect("changes-since request"),
            ))
            .unwrap()
    };

    let rebase = app
        .clone()
        .oneshot(request(
            binding.vehicle_id,
            &prior.receipt_id,
            prior.head_sequence,
        ))
        .await
        .expect("physical rebase response");
    assert_eq!(rebase.status(), StatusCode::CONFLICT);
    let rebase_raw = rebase
        .into_body()
        .collect()
        .await
        .expect("physical rebase body")
        .to_bytes();
    assert!(rebase_raw.len() <= MAX_SYNC_CONTROL_RESPONSE_BYTES);
    let rebase: serde_json::Value =
        serde_json::from_slice(&rebase_raw).expect("physical rebase JSON");
    let fixture = hub_sync_protocol_fixture("changes-since-rebase-after-compaction.json");
    assert_eq!(
        rebase
            .as_object()
            .expect("rebase object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        fixture["response"]
            .as_object()
            .expect("fixture rebase object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(
        rebase["replacement"]
            .as_object()
            .expect("replacement object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        fixture["response"]["replacement"]
            .as_object()
            .expect("fixture replacement object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(
        rebase["retry_request"]
            .as_object()
            .expect("retry object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        fixture["response"]["retry_request"]
            .as_object()
            .expect("fixture retry object")
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(rebase["kind"], "rebase_required");
    assert_eq!(rebase["reason"], "compacted");
    assert_eq!(rebase["vehicle_id"], binding.vehicle_id.to_string());
    assert_eq!(rebase["requested_base_receipt_id"], prior.receipt_id);
    assert_eq!(rebase["requested_base_manifest_schema"], "2.2");
    assert_eq!(rebase["requested_from_sequence"], prior.head_sequence);
    assert_eq!(
        rebase["replacement"]["manifest_id"],
        current.snapshot_id.to_string()
    );
    assert_eq!(rebase["replacement"]["receipt_id"], current.receipt_id);
    assert_eq!(rebase["replacement"]["sequence"], current.head_sequence);
    assert_eq!(rebase["replacement"]["manifest_schema"], "2.2");
    let chunks = rebase["replacement"]["chunks"]
        .as_array()
        .expect("replacement chunks");
    assert_eq!(chunks.len(), current.manifest.chunks.len());
    for (index, (chunk, pack)) in chunks.iter().zip(&current.manifest.chunks).enumerate() {
        assert_eq!(chunk["chunk_index"], index as u64);
        assert_eq!(chunk["pack"]["sha256"], pack.sha256.to_string());
        assert_eq!(chunk["pack"]["compressed_bytes"], pack.compressed_bytes);
        assert_eq!(
            chunk["pack"]["object_name"],
            format!("{}.sqlite.zst", pack.sha256)
        );
    }
    assert_eq!(
        rebase["retry_request"],
        serde_json::json!({
            "base_receipt_id": current.receipt_id,
            "base_manifest_schema": "2.2",
            "from_sequence": current.head_sequence,
            "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
        })
    );
    assert_hub_sync_signature(&rebase, &cursor_key);
    assert_hub_sync_signature_rejects(&rebase, &CursorKey::from_bytes([97; 32]));

    let second_rebase = app
        .clone()
        .oneshot(request(
            binding.vehicle_id,
            &second.receipt_id,
            second.head_sequence,
        ))
        .await
        .expect("second prior rebase response");
    assert_eq!(second_rebase.status(), StatusCode::CONFLICT);
    let second_rebase = response_json(second_rebase).await;
    assert_eq!(
        second_rebase["replacement"]["receipt_id"],
        current.receipt_id
    );
    assert_eq!(
        second_rebase["requested_base_receipt_id"],
        second.receipt_id
    );
    assert_hub_sync_signature(&second_rebase, &cursor_key);

    let third_rebase = app
        .clone()
        .oneshot(request(
            binding.vehicle_id,
            &third.receipt_id,
            third.head_sequence,
        ))
        .await
        .expect("third prior rebase response");
    assert_eq!(third_rebase.status(), StatusCode::CONFLICT);
    let third_rebase = response_json(third_rebase).await;
    assert_eq!(
        third_rebase["replacement"]["receipt_id"],
        current.receipt_id
    );
    assert_eq!(third_rebase["requested_base_receipt_id"], third.receipt_id);
    assert_hub_sync_signature(&third_rebase, &cursor_key);

    let noop = app
        .clone()
        .oneshot(request(
            binding.vehicle_id,
            &current.receipt_id,
            current.head_sequence,
        ))
        .await
        .expect("active no-op response");
    assert_eq!(noop.status(), StatusCode::OK);
    let noop = response_json(noop).await;
    assert_eq!(noop["kind"], "no_op");
    assert_eq!(noop["vehicle_id"], binding.vehicle_id.to_string());
    assert_eq!(noop["base_receipt_id"], current.receipt_id);
    assert_eq!(noop["base_manifest_schema"], "2.2");
    assert_eq!(noop["sequence"], current.head_sequence);
    assert_eq!(noop["manifest_schema"], "2.2");
    assert_hub_sync_signature(&noop, &cursor_key);

    for (vehicle_id, receipt_id, sequence) in [
        (
            binding.vehicle_id,
            prior.receipt_id.as_str(),
            prior.head_sequence + 1,
        ),
        (
            binding.vehicle_id,
            "pv3_unknown_receipt",
            prior.head_sequence,
        ),
        (
            binding.vehicle_id,
            other_prior.receipt_id.as_str(),
            other_prior.head_sequence,
        ),
        (
            expired_binding.vehicle_id,
            expired_prior.receipt_id.as_str(),
            expired_prior.head_sequence,
        ),
    ] {
        let response = app
            .clone()
            .oneshot(request(vehicle_id, receipt_id, sequence))
            .await
            .expect("unknown retained receipt response");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(response.headers().get(MANIFEST_SIGNATURE_HEADER).is_none());
        assert_eq!(
            response_json(response).await,
            hub_sync_protocol_fixture("changes-since-error-unknown-base-receipt.json")["response"]
                ["body"]
        );
    }

    for pack in [
        &current.manifest.chunks[0],
        current.manifest.chunks.last().expect("last current chunk"),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(&pack.relative_path)
                    .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("active successor pack response");
        assert_eq!(response.status(), StatusCode::OK);
    }
    let retained_pack = &prior.manifest.chunks[0];
    let response = app
        .oneshot(
            Request::builder()
                .uri(&retained_pack.relative_path)
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("retained prior pack response");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn hub_sync_physical_routes_fail_closed_for_retired_rebound_or_tampered_pack() {
    use std::io::Write as _;

    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let cursor_key = CursorKey::from_bytes([95; 32]);
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, candidate) =
        crate::sync::physical_fragments::tests::public_admission_candidate_fixture(
            &temp.path().join("candidate"),
            &store,
            &cursor_key,
            2,
        );
    let admission = store
        .stage_pending_physical_v3_admission(&gate, candidate)
        .expect("physical admission");
    drop(gate);
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("physical fail closed", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let request = || {
        Request::builder()
            .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
            .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
            .body(Body::empty())
            .unwrap()
    };
    let app = paired_router(store.clone(), &cursor_key);
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("initial bootstrap")
            .status(),
        StatusCode::OK
    );

    assert!(
        store
            .retire_vehicle(binding.vehicle_id, now_ms + 1)
            .expect("retire vehicle")
    );
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("retired bootstrap")
            .status(),
        StatusCode::NOT_FOUND
    );
    assert!(
        store
            .reactivate_vehicle(binding.vehicle_id)
            .expect("reactivate vehicle")
    );

    let connection = store.open().expect("catalogue");
    connection
        .execute(
            "UPDATE sources SET generation = generation + 1
              WHERE source_id = (
                    SELECT source_id FROM vehicles WHERE vehicle_id = ?1
              )",
            [binding.vehicle_id.to_string()],
        )
        .expect("advance source generation");
    drop(connection);
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("rebound bootstrap")
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let pack = &admission.manifest.chunks[0];
    let pack_uri = format!("/v1/packs/sha256/{}.sqlite.zst", pack.sha256);
    assert_eq!(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(&pack_uri)
                    .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .expect("rebound pack")
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );

    let connection = store.open().expect("catalogue");
    connection
        .execute(
            "UPDATE sources SET generation = generation - 1
              WHERE source_id = (
                    SELECT source_id FROM vehicles WHERE vehicle_id = ?1
              )",
            [binding.vehicle_id.to_string()],
        )
        .expect("restore source generation");
    drop(connection);
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("restored bootstrap")
            .status(),
        StatusCode::OK
    );

    let pack_path = store
        .packs_dir()
        .join("sha256")
        .join(format!("{}.sqlite.zst", pack.sha256));
    let pack_metadata = fs::metadata(&pack_path).expect("pack metadata");
    let original_size = pack_metadata.len();
    let original_permissions = pack_metadata.permissions();
    fs::set_permissions(&pack_path, fs::Permissions::from_mode(0o000))
        .expect("make pack unreadable sentinel");
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("metadata-only bootstrap")
            .status(),
        StatusCode::OK
    );
    let noop = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/v1/vehicles/{}/sync/changes-since",
                    binding.vehicle_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "base_receipt_id": admission.receipt_id,
                        "base_manifest_schema": "2.2",
                        "from_sequence": admission.head_sequence,
                        "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                    }))
                    .expect("metadata-only no-op request"),
                ))
                .unwrap(),
        )
        .await
        .expect("metadata-only no-op response");
    assert_eq!(noop.status(), StatusCode::OK);
    assert_eq!(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(&pack_uri)
                    .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .expect("unreadable pack response")
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    fs::set_permissions(&pack_path, original_permissions).expect("restore pack permissions");

    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(&pack_path)
        .expect("pack file");
    file.write_all(&[0]).expect("same-length pack tamper");
    drop(file);
    assert_eq!(
        fs::metadata(&pack_path).expect("tampered metadata").len(),
        original_size
    );
    assert_eq!(
        app.clone()
            .oneshot(request())
            .await
            .expect("tampered bootstrap")
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.oneshot(
            Request::builder()
                .uri(pack_uri)
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap()
        )
        .await
        .expect("tampered pack")
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn hub_sync_physical_routes_do_not_serve_a_non_public_marker() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let cursor_key = CursorKey::from_bytes([96; 32]);
    let gate = store
        .try_acquire_publication_gate()
        .expect("publication gate");
    let (binding, candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("candidate"),
            &store,
            &cursor_key,
            1,
            "physical-v3-non-public-sequence",
            0,
        );
    let admission = store
        .stage_pending_physical_v3_admission(&gate, candidate)
        .expect("private physical marker");
    drop(gate);
    assert_eq!(admission.head_sequence, 0);
    assert!(!crate::db::physical_v3_admission_is_public(&admission));
    assert!(
        store
            .pending_physical_v3_pack_for_digest(
                admission.manifest.chunks[0].sha256,
                crate::db::VehicleScope::Unrestricted,
            )
            .expect("non-public pack lookup")
            .is_none()
    );

    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("non-public physical marker", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store, &cursor_key);

    let bootstrap = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("non-public bootstrap response");
    assert_eq!(bootstrap.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(
        bootstrap.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    assert!(
        bootstrap
            .into_body()
            .collect()
            .await
            .expect("non-public bootstrap body")
            .to_bytes()
            .is_empty()
    );

    let pack = &admission.manifest.chunks[0];
    let pack_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/packs/sha256/{}.sqlite.zst", pack.sha256))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("non-public pack response");
    assert_eq!(pack_response.status(), StatusCode::NOT_FOUND);

    let changes = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/v1/vehicles/{}/sync/changes-since",
                    binding.vehicle_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "base_receipt_id": admission.receipt_id,
                        "base_manifest_schema": "2.2",
                        "from_sequence": 0,
                        "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                    }))
                    .expect("non-public changes request"),
                ))
                .unwrap(),
        )
        .await
        .expect("non-public changes response");
    assert_eq!(changes.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(
        changes.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
}

#[tokio::test]
async fn hub_sync_bootstrap_sequence_is_i_json_bounded_without_changing_legacy() {
    const MAX_I_JSON_INTEGER: u64 = 9_007_199_254_740_991;

    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([91; 32]);
    let (vehicle_id, _, _) = seed_v2_lineage(&store, &cursor_key);
    set_v2_base_sequence(&store, &cursor_key, vehicle_id, MAX_I_JSON_INTEGER);
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("I-JSON sequence admission", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store.clone(), &cursor_key);
    let request = || {
        Request::builder()
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
            .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
            .body(Body::empty())
            .unwrap()
    };

    let at_limit = app
        .clone()
        .oneshot(request())
        .await
        .expect("at-limit bootstrap response");
    assert_eq!(at_limit.status(), StatusCode::OK);
    let at_limit = response_json(at_limit).await;
    assert_eq!(at_limit["sequence"], MAX_I_JSON_INTEGER);
    assert_hub_sync_signature(&at_limit, &cursor_key);

    let unsafe_fixture = hub_sync_protocol_fixture("schema-2-1-manifest-unsafe-integer.json");
    let unsafe_sequence = unsafe_fixture["manifest"]["sequence"]
        .as_u64()
        .expect("unsafe fixture sequence");
    assert!(unsafe_sequence > MAX_I_JSON_INTEGER);
    set_v2_base_sequence(&store, &cursor_key, vehicle_id, unsafe_sequence);
    let rejected = app
        .clone()
        .oneshot(request())
        .await
        .expect("unsafe bootstrap response");
    assert_eq!(rejected.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(
        rejected.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    assert!(rejected.headers().get(MANIFEST_SIGNATURE_HEADER).is_none());
    assert!(
        rejected
            .into_body()
            .collect()
            .await
            .expect("unsafe bootstrap body")
            .to_bytes()
            .is_empty()
    );

    let legacy = app
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("legacy manifest response");
    assert_eq!(legacy.status(), StatusCode::OK);
    let legacy = response_json(legacy).await;
    assert!(legacy.get("protocol").is_some());
    assert!(legacy.get("receipt_id").is_none());
}

#[tokio::test]
async fn hub_sync_bootstrap_rejects_a_multi_pack_internal_base() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([89; 32]);
    let (vehicle_id, _, _) = seed_v2_lineage(&store, &cursor_key);
    let lineage = store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage lookup")
        .expect("published lineage");
    let second_bytes = b"second-internal-base-pack";
    let second_digest = Sha256Digest::of_bytes(second_bytes);
    let mut second = lineage.base.packs[0].clone();
    second.pack_id = Uuid::new_v4();
    second.ordinal = 1;
    second.sha256 = second_digest;
    second.relative_path = TransportPack::canonical_relative_path(second_digest);
    second.compressed_bytes = u64::try_from(second_bytes.len()).expect("second pack size");
    fs::write(
        store
            .packs_dir()
            .join("sha256")
            .join(format!("{second_digest}.sqlite.zst")),
        second_bytes,
    )
    .expect("second base pack");
    let mut packs = lineage.base.packs.clone();
    packs.push(second.clone());
    let connection = store.open().expect("base catalogue");
    connection
        .execute(
            "UPDATE sync_bases SET packs_json = ?1 WHERE vehicle_id = ?2",
            rusqlite::params![
                serde_json::to_vec(&packs).expect("base packs JSON"),
                vehicle_id.to_string()
            ],
        )
        .expect("multi-pack base catalogue");
    connection
        .execute(
            "INSERT INTO sync_packs(
                sha256, snapshot_id, ordinal, relative_path,
                compressed_bytes, uncompressed_bytes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                second.sha256.to_string(),
                second.snapshot_id.to_string(),
                i64::from(second.ordinal),
                second.relative_path,
                second.compressed_bytes as i64,
                second.uncompressed_bytes as i64,
            ],
        )
        .expect("second base pack catalogue");
    drop(connection);
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("multi-pack admission", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let response = paired_router(store, &cursor_key)
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", access.access_token.as_bearer()),
                )
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("multi-pack bootstrap response");
    assert_eq!(response.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    assert!(
        response
            .into_body()
            .collect()
            .await
            .expect("unavailable body")
            .to_bytes()
            .is_empty()
    );
}

#[tokio::test]
async fn hub_sync_bootstrap_rejects_an_internal_base_over_sixteen_mib() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([90; 32]);
    let (vehicle_id, old_digest, _) = seed_v2_lineage(&store, &cursor_key);
    let lineage = store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage lookup")
        .expect("published lineage");
    let oversized_bytes = vec![b'x'; 16 * 1024 * 1024 + 1];
    let oversized_digest = Sha256Digest::of_bytes(&oversized_bytes);
    let mut pack = lineage.base.packs[0].clone();
    pack.sha256 = oversized_digest;
    pack.relative_path = TransportPack::canonical_relative_path(oversized_digest);
    pack.compressed_bytes = u64::try_from(oversized_bytes.len()).expect("oversized pack size");
    fs::write(
        store
            .packs_dir()
            .join("sha256")
            .join(format!("{oversized_digest}.sqlite.zst")),
        &oversized_bytes,
    )
    .expect("oversized base pack");
    let connection = store.open().expect("base catalogue");
    connection
        .execute(
            "UPDATE sync_bases
                SET base_digest = ?1, packs_json = ?2
              WHERE vehicle_id = ?3",
            rusqlite::params![
                oversized_digest.to_string(),
                serde_json::to_vec(&vec![pack.clone()]).expect("base packs JSON"),
                vehicle_id.to_string(),
            ],
        )
        .expect("oversized base catalogue");
    connection
        .execute(
            "UPDATE sync_heads SET head_digest = ?1 WHERE vehicle_id = ?2",
            rusqlite::params![oversized_digest.to_string(), vehicle_id.to_string()],
        )
        .expect("oversized head catalogue");
    connection
        .execute(
            "DELETE FROM sync_packs WHERE sha256 = ?1",
            rusqlite::params![old_digest.to_string()],
        )
        .expect("remove original pack catalogue");
    connection
        .execute(
            "INSERT INTO sync_packs(
                sha256, snapshot_id, ordinal, relative_path,
                compressed_bytes, uncompressed_bytes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                pack.sha256.to_string(),
                pack.snapshot_id.to_string(),
                i64::from(pack.ordinal),
                pack.relative_path,
                pack.compressed_bytes as i64,
                pack.uncompressed_bytes as i64,
            ],
        )
        .expect("oversized pack catalogue");
    drop(connection);
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("oversized admission", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let response = paired_router(store, &cursor_key)
        .oneshot(
            Request::builder()
                .uri(format!("/v1/vehicles/{vehicle_id}/sync/manifest"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", access.access_token.as_bearer()),
                )
                .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
                .header(SYNC_PROFILE_HEADER, HUB_SYNC_PROFILE_ID)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("oversized bootstrap response");
    assert_eq!(response.status(), StatusCode::NOT_ACCEPTABLE);
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    assert!(
        response
            .into_body()
            .collect()
            .await
            .expect("unavailable body")
            .to_bytes()
            .is_empty()
    );
}

#[tokio::test]
async fn changes_since_serves_one_changed_pack_then_a_signed_noop() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([86; 32]);
    let (vehicle_id, base_digest, _) = seed_v2_lineage(&store, &cursor_key);
    let delta =
        append_v2_delta_fixture(&store, &cursor_key, vehicle_id, b"changes-since-delta-pack");
    let now_ms = current_epoch_ms().expect("pairing clock");
    let invitation = store
        .create_pairing("changes since ledger", now_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            now_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store, &cursor_key);
    let request = |receipt: String, sequence: u64| {
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "base_receipt_id": receipt,
                    "base_manifest_schema": "2.1",
                    "from_sequence": sequence,
                    "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                }))
                .expect("request JSON"),
            ))
            .unwrap()
    };

    let changed = app
        .clone()
        .oneshot(request(base_digest.to_string(), delta.from_sequence))
        .await
        .expect("changed-set response");
    assert_eq!(changed.status(), StatusCode::OK);
    assert!(changed.headers().get(header::CACHE_CONTROL).is_none());
    let changed = response_json(changed).await;
    assert_eq!(changed["vehicle_id"], vehicle_id.to_string());
    assert_eq!(changed["base_receipt_id"], base_digest.to_string());
    assert_eq!(changed["base_manifest_schema"], "2.1");
    assert_eq!(changed["from_sequence"], delta.from_sequence);
    assert_eq!(changed["to_sequence"], delta.to_sequence);
    assert_eq!(changed["manifest_schema"], "2.1");
    assert_eq!(changed["receipt_id"], delta.chain_digest.to_string());
    assert_eq!(
        changed["changed_set_sha256"],
        delta.chain_digest.to_string()
    );
    assert_eq!(changed["pack"]["sha256"], delta.pack.sha256.to_string());
    assert_eq!(
        changed["pack"]["object_name"],
        format!("{}.sqlite.zst", delta.pack.sha256)
    );
    assert_eq!(
        changed["pack"]["compressed_bytes"],
        delta.pack.compressed_bytes
    );
    assert_hub_sync_signature(&changed, &cursor_key);

    let noop = app
        .oneshot(request(delta.chain_digest.to_string(), delta.to_sequence))
        .await
        .expect("no-op response");
    assert_eq!(noop.status(), StatusCode::OK);
    let noop = response_json(noop).await;
    assert_eq!(noop["kind"], "no_op");
    assert_eq!(noop["vehicle_id"], vehicle_id.to_string());
    assert_eq!(noop["base_receipt_id"], delta.chain_digest.to_string());
    assert_eq!(noop["base_manifest_schema"], "2.1");
    assert_eq!(noop["sequence"], delta.to_sequence);
    assert_eq!(noop["manifest_schema"], "2.1");
    assert_hub_sync_signature(&noop, &cursor_key);
}

#[tokio::test]
async fn changes_since_rebases_retained_checkpoint_and_rejects_unknown_receipt() {
    let temp = crate::private_tempdir().expect("temp directory");
    let store = HubStore::initialize(temp.path()).expect("store");
    let cursor_key = CursorKey::from_bytes([87; 32]);
    let (vehicle_id, base_digest, _) = seed_v2_lineage(&store, &cursor_key);
    let base = store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("base lineage lookup")
        .expect("base lineage");
    let current = append_v2_delta_fixture(
        &store,
        &cursor_key,
        vehicle_id,
        b"current-compacted-delta-pack",
    );

    let retired_bytes = b"retired-pre-compaction-delta-pack";
    let retired_digest = Sha256Digest::of_bytes(retired_bytes);
    let retired_pack = TransportPack {
        pack_id: Uuid::new_v4(),
        snapshot_id: base.base.snapshot_id,
        ordinal: 1,
        schema: HUB_PROJECTION_SCHEMA_V2,
        format: PackFormat::HubProjectionSqlite,
        compression: PackCompression::Zstd,
        relative_path: TransportPack::canonical_relative_path(retired_digest),
        sha256: retired_digest,
        compressed_bytes: u64::try_from(retired_bytes.len()).expect("retired pack size"),
        uncompressed_bytes: 100,
        row_count: 1,
        sequence: SequenceRange {
            from_exclusive: base.head_sequence,
            to_inclusive: base.head_sequence + 1,
        },
        tables: vec![MirrorTable::Car],
    };
    let retired_delta = LineageDelta {
        from_sequence: base.head_sequence,
        to_sequence: base.head_sequence + 1,
        parent_chain_digest: base.head_digest,
        chain_digest: canonical_delta_chain_digest(base.head_digest, retired_digest),
        pack_digest: retired_digest,
        pack: retired_pack,
    };
    let mut retired = base.clone();
    retired.deltas.push(retired_delta.clone());
    retired.head_sequence = retired_delta.to_sequence;
    retired.head_digest = retired_delta.chain_digest;
    let binding = store
        .v2_projection_binding(vehicle_id)
        .expect("projection binding");
    retired.terminal_cursor = OpaqueCursor::issue(
        &cursor_key,
        CursorClaims {
            protocol: ProtocolVersion { major: 1, minor: 0 },
            schema: HUB_PROJECTION_SCHEMA_V2,
            installation_id: binding.installation_id,
            account_id: binding.account_id,
            vehicle_id,
            generation: binding.generation,
            sequence: retired.head_sequence,
        },
    )
    .expect("retired cursor");
    retired.validate().expect("retired lineage");
    let retired_at_ms = current_epoch_ms().expect("retirement clock");
    store
        .open()
        .expect("retired catalogue")
        .execute(
            "INSERT INTO sync_retired_lineages(
                vehicle_id, head_digest, manifest_json, retired_at_ms, expires_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                vehicle_id.to_string(),
                retired.head_digest.to_string(),
                serde_json::to_vec(&retired).expect("retired lineage JSON"),
                retired_at_ms,
                retired_at_ms + 60_000,
            ],
        )
        .expect("retired lineage catalogue");
    let invitation = store
        .create_pairing("changes since compaction", retired_at_ms - 1, i64::MAX)
        .expect("pairing invitation");
    let access = store
        .claim_pairing(
            invitation.pairing_id,
            invitation.secret(),
            "test client",
            retired_at_ms,
        )
        .expect("paired access");
    let bearer = access.access_token.as_bearer().to_owned();
    let app = paired_router(store, &cursor_key);
    let request = |receipt: &str, sequence: u64| {
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{vehicle_id}/sync/changes-since"))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "base_receipt_id": receipt,
                    "base_manifest_schema": "2.1",
                    "from_sequence": sequence,
                    "schema_version_range": {"minimum": "2.1", "maximum": "2.2"}
                }))
                .expect("request JSON"),
            ))
            .unwrap()
    };

    let rebase = app
        .clone()
        .oneshot(request(
            &retired_delta.chain_digest.to_string(),
            retired_delta.to_sequence,
        ))
        .await
        .expect("rebase response");
    assert_eq!(rebase.status(), StatusCode::CONFLICT);
    let rebase = response_json(rebase).await;
    assert_eq!(rebase["kind"], "rebase_required");
    assert_eq!(rebase["reason"], "compacted");
    assert_eq!(rebase["vehicle_id"], vehicle_id.to_string());
    assert_eq!(
        rebase["requested_base_receipt_id"],
        retired_delta.chain_digest.to_string()
    );
    assert_eq!(rebase["requested_from_sequence"], retired_delta.to_sequence);
    assert_eq!(rebase["replacement"]["receipt_id"], base_digest.to_string());
    assert_eq!(rebase["replacement"]["sequence"], base.base.sequence);
    assert_eq!(rebase["replacement"]["manifest_schema"], "2.1");
    assert_eq!(
        rebase["replacement"]["manifest_id"],
        base.base.snapshot_id.to_string()
    );
    assert_eq!(
        rebase["retry_request"]["base_receipt_id"],
        base_digest.to_string()
    );
    assert_eq!(rebase["retry_request"]["from_sequence"], base.base.sequence);
    assert_eq!(
        rebase["retry_request"]["schema_version_range"],
        serde_json::json!({"minimum": "2.1", "maximum": "2.2"})
    );
    assert_hub_sync_signature(&rebase, &cursor_key);

    let unknown = app
        .oneshot(request("receipt_unknown_999999", 42))
        .await
        .expect("unknown receipt response");
    assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(unknown.headers().get(header::CACHE_CONTROL).is_none());
    let unknown = response_json(unknown).await;
    let expected: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-unknown-base-receipt.json"
    )))
    .expect("unknown-receipt fixture");
    assert_eq!(unknown, expected["response"]["body"]);

    assert_ne!(current.chain_digest, retired_delta.chain_digest);
}

/// The overlay slot is process-wide: tests that install one take turns.
pub(super) static LIVE_SLOT_TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Takes the process-wide overlay slot back when a test ends, however it ends.
pub(super) struct UninstallLiveOverlay;

impl Drop for UninstallLiveOverlay {
    fn drop(&mut self) {
        crate::runtime::live_overlay::uninstall();
    }
}

#[tokio::test]
async fn hub_sync_15_live_routes_follow_the_profile_rules_for_a_head_without_live_steps() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x15; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding, candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("head"), &store, &key, 1, "profile15", 1);
    let head = store.stage_pending_physical_v3_admission(&gate, candidate).expect("head");
    drop(gate);
    let invitation = store.create_pairing("profile15", now - 1, i64::MAX).expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
        .expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let get_manifest = || {
        Request::builder()
            .uri(format!("/v1/vehicles/{}/sync/manifest", binding.vehicle_id))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(SYNC_PROFILE_HEADER, hub_sync_v1::HUB_SYNC_PROFILE_15)
            .header(SUPPORTED_SCHEMAS_HEADER, "2.1,2.2")
            .body(Body::empty())
            .unwrap()
    };
    let signing = ManifestSigning::from_cursor_key(&key);
    let live_manifest = signing.signed_physical_manifest_document_live(&head).expect("live manifest");
    let live_sha = Sha256Digest::of_bytes(&live_manifest);
    let post = |base_live_sequence: u64, base_receipt_id: &str| {
        let payload = serde_json::json!({
            "source": {"installation_id":binding.installation_id,"account_id":binding.account_id,
                "vehicle_id":binding.vehicle_id,"generation":binding.generation,
                "selected_car_id":binding.selected_car_id},
            "base_receipt_id":base_receipt_id,"base_manifest_id":head.snapshot_id.to_string(),
            "base_manifest_sha256":live_sha.to_string(),"base_manifest_schema":"2.2",
            "from_sequence":head.head_sequence,"base_live_sequence":base_live_sequence,
            "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
            "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
        });
        Request::builder()
            .method("POST")
            .uri(format!("/v1/vehicles/{}/sync/changes-since", binding.vehicle_id))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&payload).unwrap()))
            .unwrap()
    };

    // Only a discovery profile that defines the live token may name it.
    let assert_discovery = async |enabled: bool| {
        for profile in [
            None,
            Some(hub_sync_v1::HUB_SYNC_PROFILE_15),
            Some("hub-sync-v1@1.7.0"),
        ] {
            let mut request = Request::builder().uri("/.well-known/tesatlas-hub");
            if let Some(profile) = profile {
                request = request.header(SYNC_PROFILE_HEADER, profile);
            }
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let discovery = response_json(response).await;
            let capabilities = discovery["capabilities"].as_array().unwrap();
            assert_eq!(
                capabilities.iter().any(|name| name == "sync.live"),
                enabled && profile == Some("hub-sync-v1@1.7.0"),
                "{profile:?}"
            );
        }
    };
    // A Hub that does not serve the overlay does not know the profile or the member.
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    crate::runtime::live_overlay::uninstall();
    assert_discovery(false).await;
    let selected = app.clone().oneshot(get_manifest()).await.unwrap();
    assert_eq!(selected.status(), StatusCode::NOT_ACCEPTABLE);
    assert!(selected.into_body().collect().await.unwrap().to_bytes().is_empty());
    let unknown_member = app.clone().oneshot(post(0, &head.receipt_id)).await.unwrap();
    assert_eq!(unknown_member.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // With the overlay: the 1.5 bootstrap is the 1.4 manifest plus the signed
    // live sequence 0.
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&temp.path().join("overlay")).expect("overlay");
    crate::runtime::live_overlay::install(overlay);
    assert_discovery(true).await;
    let selected = app.clone().oneshot(get_manifest()).await.unwrap();
    assert_eq!(selected.status(), StatusCode::OK);
    let raw = selected.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(raw.as_ref(), live_manifest.as_slice());
    let manifest: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(manifest["live_sequence"], 0);
    assert_hub_sync_signature(&manifest, &key);
    assert_ne!(
        Sha256Digest::of_bytes(&raw),
        Sha256Digest::of_bytes(&signing.signed_physical_manifest_document(&head).unwrap()),
        "the 1.5 manifest has its own digest"
    );

    // The head at live position 0 is a signed no-op naming the live sequence.
    let noop = app.clone().oneshot(post(0, &head.receipt_id)).await.unwrap();
    assert_eq!(noop.status(), StatusCode::OK);
    let noop = response_json(noop).await;
    assert_eq!(noop["kind"], "no_op");
    assert_eq!(noop["live_sequence"], 0);
    assert_eq!(noop["base_manifest_schema"], "2.2");
    assert_hub_sync_signature(&noop, &key);

    // A live position this Hub never signed, and a head it never served.
    let ahead = app.clone().oneshot(post(3, &head.receipt_id)).await.unwrap();
    assert_eq!(ahead.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response_json(ahead).await["code"], "unknown_base_receipt");
    let unknown = app.clone().oneshot(post(0, "receipt-never-served")).await.unwrap();
    assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response_json(unknown).await["code"], "unknown_base_receipt");
}

pub(super) struct NoRoutes;

impl crate::runtime::live_overlay::RouteSource for NoRoutes {
    async fn sessions(
        &self,
        _: Vec<i64>,
        _: Vec<i64>,
    ) -> Result<crate::source_db_reader::LiveSessionRows, String> {
        Ok(crate::source_db_reader::LiveSessionRows::default())
    }
}

#[tokio::test]
async fn hub_sync_15_live_rebase_names_the_head_that_replaced_the_base() {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x16; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding, first_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("first"), &store, &key, 1, "profile14", 1);
    let first = store.stage_pending_physical_v3_admission(&gate, first_candidate).expect("first head");
    drop(gate);

    // The overlay binds the first head and serves it.
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&temp.path().join("overlay")).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let caught_up = overlay
        .catch_up(&store, &key, binding.vehicle_id, &NoRoutes, now)
        .await
        .expect("catch-up");
    assert!(
        matches!(caught_up, crate::runtime::live_overlay::CatchUp::Serving { steps: 0, live_sequence: 0 }),
        "{caught_up:?}"
    );

    // A later head replaces it.
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (_, second_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("second"), &store, &key, 2, "profile14", 2);
    let second_preview = crate::db::physical_v3_admission_from_manifest(&second_candidate.manifest, binding.selected_car_id)
        .expect("second identity");
    let delta = crate::import::source_db::physical_delta_pack::prepare_changed_set(
        &first, &second_preview, &binding, &key,
        Sha256Digest::of_bytes(b"synthetic target raw"), store.packs_dir(), 0,
    )
    .expect("bounded changed set");
    let second = store
        .rotate_pending_physical_v3_admission_with_delta_at(&gate, second_candidate, Some(delta), now)
        .expect("atomic rotation");
    store
        .activate_pending_physical_v3_rotation_at(&gate, binding.vehicle_id, &first.receipt_id, now)
        .expect("public successor");
    drop(gate);

    let invitation = store.create_pairing("profile15-rebase", now - 1, i64::MAX).expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
        .expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let signing = ManifestSigning::from_cursor_key(&key);
    let first_sha = Sha256Digest::of_bytes(&signing.signed_physical_manifest_document_live(&first).unwrap());
    let second_sha = Sha256Digest::of_bytes(&signing.signed_physical_manifest_document_live(&second).unwrap());
    let source = serde_json::json!({"installation_id":binding.installation_id,"account_id":binding.account_id,
        "vehicle_id":binding.vehicle_id,"generation":binding.generation,"selected_car_id":binding.selected_car_id});
    let request = serde_json::json!({
        "source": source,
        "base_receipt_id":first.receipt_id,"base_manifest_id":first.snapshot_id.to_string(),
        "base_manifest_sha256":first_sha.to_string(),"base_manifest_schema":"2.2",
        "from_sequence":first.head_sequence,"base_live_sequence":0,
        "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
        "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
    });
    let post = |value: &serde_json::Value| {
        Request::builder()
            .method("POST")
            .uri(format!(
                "/v1/vehicles/{}/sync/changes-since",
                binding.vehicle_id
            ))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(value).unwrap()))
            .unwrap()
    };
    let mut decimal = request.clone();
    decimal["base_live_sequence"] = serde_json::json!(0.0);
    assert_eq!(
        app.clone().oneshot(post(&decimal)).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let response = app.clone().oneshot(post(&request)).await.unwrap();
    let status = response.status();
    let hint = response_json(response).await;
    assert_eq!(status, StatusCode::CONFLICT, "{hint}");
    assert_eq!(hint["kind"], "rebase_required");
    assert_eq!(hint["reason"], "head_changed");
    assert_eq!(hint["requested_live_sequence"], 0);
    assert_eq!(hint["requested_base"]["receipt_id"], first.receipt_id);
    assert_eq!(hint["replacement"]["receipt_id"], second.receipt_id);
    assert_eq!(hint["replacement"]["manifest_sha256"], second_sha.to_string());
    assert_eq!(hint["replacement"]["schema_version"], "2.2");
    assert!(!hint["replacement"]["chunks"].as_array().unwrap().is_empty());
    assert_eq!(hint["retry_request"]["base_receipt_id"], second.receipt_id);
    assert_eq!(hint["retry_request"]["base_manifest_sha256"], second_sha.to_string());
    assert_eq!(hint["retry_request"]["base_live_sequence"], 0);
    assert_eq!(hint["retry_request"]["source"], source);
    assert_hub_sync_signature(&hint, &key);
    let mut alias = request.clone();
    alias["accepted_changed_set_formats"] = serde_json::json!(["tesatlas-physical-v3-delta-v1"]);
    let renamed = app.oneshot(post(&alias)).await.unwrap();
    assert_eq!(renamed.status(), StatusCode::CONFLICT);
    let renamed = response_json(renamed).await;
    assert_hub_sync_signature(&renamed, &key);
    assert_eq!(renamed["retry_request"], hint["retry_request"]);
}

/// A head published by a 1.4 changed set, and the signed commitment a 1.4
/// client that reached it through that changed set holds.
struct HeadPublished14 {
    temp: tempfile::TempDir,
    store: HubStore,
    key: CursorKey,
    vehicle_id: Uuid,
    first_receipt_id: String,
    second_receipt_id: String,
    ordered_chunks_sha256: String,
    held: String,
    now: i64,
}

async fn head_published_by_a_14_changed_set() -> HeadPublished14 {
    let temp = crate::private_tempdir().expect("private test root");
    let store = HubStore::initialize(temp.path().join("store")).expect("store");
    let key = CursorKey::from_bytes([0x18; 32]);
    let now = current_epoch_ms().expect("clock");
    let gate = store.try_acquire_publication_gate().expect("gate");
    let (binding, first_candidate) = crate::sync::physical_fragments::tests::
        public_admission_candidate_fixture_for_source_and_sequence(
            &temp.path().join("first"), &store, &key, 1, "upgrade14", 1);
    let first = store.stage_pending_physical_v3_admission(&gate, first_candidate).expect("first head");
    // The importer passes the sealed stage digest: anything but the chunk
    // digest. The head's snapshot ID derives from it, as a publication's does.
    let stage_commitment = Sha256Digest::of_bytes(b"sealed stage of the second head");
    let (_, second_candidate) = crate::sync::physical_fragments::tests::public_admission_candidate_fixture_with_snapshot(
        &temp.path().join("second"), &store, &key, 2, "upgrade14", 2,
        |binding| crate::physical_publication::physical_v3_snapshot_id(stage_commitment, binding),
    );
    let second_preview = crate::db::physical_v3_admission_from_manifest(&second_candidate.manifest, binding.selected_car_id)
        .expect("second identity");
    let delta = crate::import::source_db::physical_delta_pack::prepare_changed_set(
        &first, &second_preview, &binding, &key, stage_commitment, store.packs_dir(), 0,
    )
    .expect("bounded changed set");
    let second = store
        .rotate_pending_physical_v3_admission_with_delta_at(&gate, second_candidate, Some(delta), now)
        .expect("atomic rotation");
    store
        .activate_pending_physical_v3_rotation_at(&gate, binding.vehicle_id, &first.receipt_id, now)
        .expect("public successor");
    drop(gate);
    assert_ne!(second.ordered_chunks_sha256, stage_commitment);

    // The 1.4 client reaches the second head through the signed changed set.
    let invitation = store.create_pairing("upgrade14", now - 1, i64::MAX).expect("invite");
    let access = store
        .claim_pairing(invitation.pairing_id, invitation.secret(), "client", now)
        .expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let signing = ManifestSigning::from_cursor_key(&key);
    let first_sha = Sha256Digest::of_bytes(&signing.signed_physical_manifest_document(&first).unwrap());
    let request14 = serde_json::json!({
        "source": {"installation_id":binding.installation_id,"account_id":binding.account_id,
            "vehicle_id":binding.vehicle_id,"generation":binding.generation,
            "selected_car_id":binding.selected_car_id},
        "base_receipt_id":first.receipt_id,"base_manifest_id":first.snapshot_id.to_string(),
        "base_manifest_sha256":first_sha.to_string(),"base_manifest_schema":"2.2",
        "from_sequence":first.head_sequence,
        "schema_version_range":{"minimum":"2.2","maximum":"2.2"},
        "accepted_changed_set_formats":[hub_sync_v1::PHYSICAL_DELTA_FORMAT],
    });
    let changed = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/v1/vehicles/{}/sync/changes-since", binding.vehicle_id))
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&request14).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::OK);
    let receipt14 = response_json(changed).await;
    assert_eq!(receipt14["kind"], "physical_changed_set");
    assert_eq!(receipt14["target"]["receipt_id"], second.receipt_id);
    assert_hub_sync_signature(&receipt14, &key);
    let held = receipt14["target_raw_sha256"].as_str().expect("commitment").to_owned();
    assert_eq!(held, stage_commitment.to_string());
    HeadPublished14 {
        store,
        key,
        vehicle_id: binding.vehicle_id,
        first_receipt_id: first.receipt_id.clone(),
        second_receipt_id: second.receipt_id.clone(),
        ordered_chunks_sha256: second.ordered_chunks_sha256.to_string(),
        held,
        now,
        temp,
    }
}

/// Review H-8: a 1.4 client that reached a head through a signed 1.4 changed
/// set holds that receipt's `target_raw_sha256`; once it selects 1.5, every
/// live step of the head must carry the same commitment, for the life of the
/// head, even after the transition that recorded it expires.
#[tokio::test]
async fn hub_sync_15_live_steps_carry_the_commitment_of_the_14_receipt_that_published_the_head() {
    let HeadPublished14 { temp, store, key, vehicle_id, second_receipt_id, held, now, .. } =
        head_published_by_a_14_changed_set().await;
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&temp.path().join("overlay")).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let caught_up = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(caught_up, crate::runtime::live_overlay::CatchUp::Serving { .. }), "{caught_up:?}");
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(held.as_str()));

    // The transition expires with its base: the bound head keeps its
    // commitment and is not rotated.
    let connection = store.open().unwrap();
    connection
        .execute("DELETE FROM physical_v3_delta_packs WHERE target_receipt_id = ?1", [second_receipt_id.as_str()])
        .unwrap();
    connection
        .execute("DELETE FROM physical_v3_delta_transitions WHERE target_receipt_id = ?1", [second_receipt_id.as_str()])
        .unwrap();
    drop(connection);
    assert_eq!(
        store.physical_v3_published_target_raw_sha256(vehicle_id, &second_receipt_id).unwrap().as_deref(),
        Some(held.as_str()),
        "the commitment was recorded when the head was published"
    );
    let again = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(
        matches!(again, crate::runtime::live_overlay::CatchUp::Serving { steps: 0, live_sequence: 0 }),
        "{again:?}"
    );
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(held.as_str()));
}

/// Review H-8, second round: catalogue maintenance expires the base (and with
/// it the transition) while the overlay is off; the overlay that first binds
/// the head afterwards still binds the commitment the 1.4 client holds. An
/// overlay an earlier build bound with the chunk digest is corrected while it
/// has signed nothing, and folded into a new head once it has.
#[tokio::test]
async fn the_14_commitment_survives_transition_expiry_before_the_first_bind_and_a_wrong_bind_is_repaired() {
    let HeadPublished14 { temp, store, key, vehicle_id, first_receipt_id, second_receipt_id, ordered_chunks_sha256, held, now } =
        head_published_by_a_14_changed_set().await;
    assert_ne!(held, ordered_chunks_sha256);
    let connection = store.open().unwrap();
    connection
        .execute("DELETE FROM retained_physical_v3_admissions WHERE receipt_id = ?1", [first_receipt_id.as_str()])
        .unwrap();
    let transitions: i64 = connection
        .query_row("SELECT COUNT(*) FROM physical_v3_delta_transitions WHERE target_receipt_id = ?1", [second_receipt_id.as_str()], |row| row.get(0))
        .unwrap();
    assert_eq!(transitions, 0, "the transition expired with its base");
    drop(connection);

    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;
    let dir = temp.path().join("overlay");
    let overlay = crate::runtime::live_overlay::LiveOverlay::open(&dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let caught_up = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(caught_up, crate::runtime::live_overlay::CatchUp::Serving { .. }), "{caught_up:?}");
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(held.as_str()), "first bind after expiry");

    // An earlier build bound the same head with the chunk digest and signed nothing.
    let live = rusqlite::Connection::open(dir.join("live.sqlite")).unwrap();
    live.execute("UPDATE live_heads SET target_raw_sha256 = ?1 WHERE vehicle_id = ?2", [ordered_chunks_sha256.as_str(), &vehicle_id.to_string()])
        .unwrap();
    let repaired = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(repaired, crate::runtime::live_overlay::CatchUp::Serving { steps: 0, live_sequence: 0 }), "{repaired:?}");
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(held.as_str()), "corrected in place");

    // One that already signed a step with it: the head is folded, never
    // changed between its steps.
    live.execute(
        "UPDATE live_heads SET target_raw_sha256 = ?1, live_position = 1, high_water = 1 WHERE vehicle_id = ?2",
        [ordered_chunks_sha256.as_str(), &vehicle_id.to_string()],
    )
    .unwrap();
    let folded = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(folded, crate::runtime::live_overlay::CatchUp::Fold(_)), "{folded:?}");
    let reason: Option<String> = live
        .query_row("SELECT rotation_reason FROM live_heads WHERE vehicle_id = ?1", [vehicle_id.to_string()], |row| row.get(0))
        .unwrap();
    assert_eq!(reason.as_deref(), Some("commitment_repair"));
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(ordered_chunks_sha256.as_str()));
}

/// Review H-8, third round: a head an earlier build published through a 1.4
/// changed set, whose transition (and its base) expired before the upgrade
/// that records commitments. The migration finds nothing to backfill. With the
/// head's kept sealed stage deriving its snapshot ID, the first bind takes the
/// commitment from it and the first signed live step carries the value the
/// App's saved 1.4 receipt holds. Without that (no kept stage, or one of
/// another head) the head serves its no-ops but signs no step: the step it
/// would sign folds it into a new head; one an earlier build already signed
/// steps for folds at once.
#[tokio::test]
async fn a_head_whose_transition_expired_before_the_upgrade_signs_its_14_commitment_or_folds() {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay};
    let HeadPublished14 { temp, store, key, vehicle_id, first_receipt_id, second_receipt_id, ordered_chunks_sha256, held, now } =
        head_published_by_a_14_changed_set().await;
    assert_ne!(held, ordered_chunks_sha256);
    // The catalogue as the earlier build left it: the base and the transition
    // expired, and no commitment record.
    let connection = store.open().unwrap();
    connection
        .execute("DELETE FROM retained_physical_v3_admissions WHERE receipt_id = ?1", [first_receipt_id.as_str()])
        .unwrap();
    connection.execute_batch("DROP TABLE physical_v3_head_commitments").unwrap();
    drop(connection);
    drop(store);
    let store = HubStore::initialize(temp.path().join("store")).expect("upgraded store");
    assert_eq!(
        store.physical_v3_published_target_raw_sha256(vehicle_id, &second_receipt_id).unwrap(),
        None,
        "the migration has no transition to recover the commitment from"
    );
    let admission = store.pending_physical_v3_control_admission_for_vehicle(vehicle_id).unwrap().expect("head");
    assert_eq!(admission.receipt_id, second_receipt_id);
    let binding = store.v2_projection_binding(vehicle_id).expect("binding");
    let kept = |stage: &str| {
        store
            .open()
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO hub_metadata(key, value) VALUES (?1, ?2)",
                [
                    format!("physical_v3_kept:{vehicle_id}"),
                    serde_json::json!({"stage": stage, "source": Sha256Digest::of_bytes(b"kept source").to_string()}).to_string(),
                ],
            )
            .unwrap();
    };
    let update = |revision: i64| crate::db::SyncMutation {
        vehicle_id,
        revision,
        entity: "update".to_owned(),
        entity_id: 900 + revision,
        car_id: binding.selected_car_id,
        operation: "upsert".to_owned(),
        payload_json: serde_json::json!({"id": 900 + revision, "car_id": binding.selected_car_id,
            "start_date_ms": now - 7_200_000, "end_date_ms": now - 3_600_000, "version": "2026.44"}).to_string(),
    };
    let reason = |dir: &std::path::Path| -> Option<String> {
        rusqlite::Connection::open(dir.join("live.sqlite"))
            .unwrap()
            .query_row("SELECT rotation_reason FROM live_heads WHERE vehicle_id = ?1", [vehicle_id.to_string()], |row| row.get(0))
            .unwrap()
    };

    let invitation = store.create_pairing("legacy14", now - 1, i64::MAX).expect("invite");
    let access = store.claim_pairing(invitation.pairing_id, invitation.secret(), "client", now).expect("paired access");
    let bearer = access.access_token.as_bearer();
    let app = paired_router(store.clone(), &key);
    let live_sha = Sha256Digest::of_bytes(&ManifestSigning::from_cursor_key(&key).signed_physical_manifest_document_live(&admission).unwrap());
    let changes = |base_live_sequence: u64| {
        let payload = serde_json::json!({
            "source": {"installation_id":binding.installation_id,"account_id":binding.account_id,
                "vehicle_id":binding.vehicle_id,"generation":binding.generation,
                "selected_car_id":binding.selected_car_id},
            "base_receipt_id":admission.receipt_id,"base_manifest_id":admission.snapshot_id.to_string(),
            "base_manifest_sha256":live_sha.to_string(),"base_manifest_schema":"2.2",
            "from_sequence":admission.head_sequence,"base_live_sequence":base_live_sequence,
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
    };
    let _turn = LIVE_SLOT_TURN.lock().await;
    let _slot = UninstallLiveOverlay;

    // The head's own kept sealed stage: its digest derives the head's
    // snapshot ID, so it is what the 1.4 changed set signed.
    kept(&held);
    let derived_dir = temp.path().join("overlay-derived");
    let overlay = LiveOverlay::open(&derived_dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let bound = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
    assert_eq!(overlay.bound_commitment(vehicle_id).as_deref(), Some(held.as_str()), "first bind after the upgrade");
    assert!(matches!(overlay.apply_for_test(vehicle_id, &[update(1)]), crate::sync::physical_live::ApplyOutcome::Applied { .. }));
    let published = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(published, CatchUp::Serving { steps: 1, live_sequence: 1 }), "{published:?}");
    let step = app.clone().oneshot(changes(0)).await.unwrap();
    assert_eq!(step.status(), StatusCode::OK);
    let step = response_json(step).await;
    assert_eq!(step["kind"], "physical_changed_set");
    assert_eq!(step["live_sequence"], 1);
    assert_hub_sync_signature(&step, &key);
    assert_eq!(step["target_raw_sha256"].as_str(), Some(held.as_str()), "the step carries the App's saved 1.4 commitment");
    assert_eq!(reason(&derived_dir), None);

    // No kept stage of this head (another head's is kept): the commitment is
    // unknown. No-ops are served; the step that would be signed folds.
    kept(&Sha256Digest::of_bytes(b"sealed stage of another head").to_string());
    let unknown_dir = temp.path().join("overlay-unknown");
    let overlay = LiveOverlay::open(&unknown_dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let bound = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
    let noop = app.clone().oneshot(changes(0)).await.unwrap();
    assert_eq!(noop.status(), StatusCode::OK);
    assert_eq!(response_json(noop).await["kind"], "no_op");
    assert!(matches!(overlay.apply_for_test(vehicle_id, &[update(1)]), crate::sync::physical_live::ApplyOutcome::Applied { .. }));
    let folded = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(folded, CatchUp::Fold(_)), "no step is signed against an unknown commitment: {folded:?}");
    assert_eq!(reason(&unknown_dir).as_deref(), Some("commitment_unknown"));
    assert_eq!(overlay.live_position(vehicle_id).unwrap().map(|(_, position)| position), Some(0), "nothing signed");
    let paused = app.clone().oneshot(changes(0)).await.unwrap();
    assert_eq!(paused.status(), StatusCode::SERVICE_UNAVAILABLE, "live service waits for the new head");

    // An earlier build bound the head (with the chunk digest) and signed a
    // step: it folds at once.
    let signed_dir = temp.path().join("overlay-signed");
    let overlay = LiveOverlay::open(&signed_dir).expect("overlay");
    crate::runtime::live_overlay::install(overlay.clone());
    let bound = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(bound, CatchUp::Serving { steps: 0, live_sequence: 0 }), "{bound:?}");
    rusqlite::Connection::open(signed_dir.join("live.sqlite"))
        .unwrap()
        .execute("UPDATE live_heads SET live_position = 1, high_water = 1 WHERE vehicle_id = ?1", [vehicle_id.to_string()])
        .unwrap();
    let folded = overlay.catch_up(&store, &key, vehicle_id, &NoRoutes, now).await.expect("catch-up");
    assert!(matches!(folded, CatchUp::Fold(_)), "{folded:?}");
    assert_eq!(reason(&signed_dir).as_deref(), Some("commitment_unknown"));
}
