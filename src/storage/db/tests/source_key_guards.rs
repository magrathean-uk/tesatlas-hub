// SPDX-License-Identifier: AGPL-3.0-only
use super::*;

#[test]
fn import_guard_refusal_preserves_every_catalogue_row() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    store
        .register_import_source("home-source", 1000, false)
        .unwrap();
    let before = schema_floor::schema_snapshot(&store.open().unwrap());
    assert!(matches!(
        store.register_import_source("unmatched-private-key", 2000, false),
        Err(StoreError::UnmatchedImportSource { .. })
    ));
    assert_eq!(schema_floor::schema_snapshot(&store.open().unwrap()), before);
}

#[test]
fn concurrent_first_import_registration_has_one_winner() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    let barrier = Arc::new(std::sync::Barrier::new(3));
    let threads = ["home-source", "garage-source"].map(|key| {
        let store = store.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            barrier.wait();
            store.register_import_source(key, 1000, false)
        })
    });
    barrier.wait();
    let results = threads.map(|thread| thread.join().unwrap());
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| matches!(result, Err(StoreError::UnmatchedImportSource { .. })))
            .count(),
        1
    );
    assert_eq!(
        stored_import_source_keys(&store.open().unwrap())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn read_only_import_preflight_preserves_current_store_and_absent_root() {
    let temporary = crate::private_tempdir().unwrap();
    let absent = temporary.path().join("absent");
    HubStore::preflight_import_source_key(&absent, "default", false).unwrap();
    assert!(!absent.exists());
    for materialised_schema in [false, true] {
        let fresh = temporary.path().join(if materialised_schema {
            "empty-schema"
        } else {
            "empty-file"
        });
        fs::create_dir(&fresh).unwrap();
        fs::set_permissions(&fresh, fs::Permissions::from_mode(0o700)).unwrap();
        let path = fresh.join("hub.sqlite");
        fs::write(&path, []).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        if materialised_schema {
            Connection::open(&path)
                .unwrap()
                .execute_batch("CREATE TABLE disposable(id INTEGER); DROP TABLE disposable;")
                .unwrap();
        }
        let before = fs::read(&path).unwrap();
        HubStore::preflight_import_source_key(&fresh, "default", false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!fresh.join("packs").exists());
    }
    let store = HubStore::initialize(temporary.path()).unwrap();
    store
        .register_import_source("home-source", 1000, false)
        .unwrap();
    store.checkpoint_catalogue_for_immutable_read().unwrap();
    let before = fs::read(store.database_path()).unwrap();
    assert!(matches!(
        HubStore::preflight_import_source_key(temporary.path(), "other-source", false),
        Err(StoreError::UnmatchedImportSource { .. })
    ));
    HubStore::preflight_import_source_key(temporary.path(), "home-source", false).unwrap();
    HubStore::preflight_import_source_key(temporary.path(), "other-source", true).unwrap();
    assert_eq!(fs::read(store.database_path()).unwrap(), before);
}

#[test]
fn key_only_registration_accepts_every_valid_byte_length_and_repairs_missing_aliases() {
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path()).unwrap();
    let source = SourceDescriptor::new("owner_api_compat", "long-keys");
    let owner = store.register_source(&source, 1000).unwrap();
    let mut seen = std::collections::HashSet::new();
    for key in [
        "a".repeat(219),
        "a".repeat(220),
        "a".repeat(256),
        "é".repeat(128),
    ] {
        let descriptor = VehicleDescriptor::new(owner.source_id, key.clone());
        let vehicle = store.register_vehicle(&descriptor, 1100).unwrap();
        assert!(seen.insert(vehicle.vehicle_id));
        let first = ObservationInput {
            source_id: owner.source_id,
            vehicle_id: vehicle.vehicle_id,
            observed_at_ms: 1200,
            payload: serde_json::json!({"speed":0}),
        };
        assert!(store.append_observation(&first, 1201).unwrap().inserted);
        assert_eq!(
            store.history_vehicle_for_source(&source, &key).unwrap(),
            Some(vehicle.vehicle_id)
        );
        assert!(
            store
                .registered_vehicle_unchanged(&source, &descriptor)
                .unwrap()
                .is_some()
        );
        let db = store.open().unwrap();
        let alias:String=db.query_row("SELECT alias_value FROM vehicle_identity_aliases WHERE vehicle_id=?1 AND alias_kind='source_key'",[vehicle.vehicle_id.to_string()],|r|r.get(0)).unwrap();
        if key.len() == 219 {
            assert_eq!(alias, format!("{}:{key}", owner.source_id));
        }
        assert_eq!(db.execute("DELETE FROM vehicle_identity_aliases WHERE vehicle_id=?1 AND alias_kind='source_key'",[vehicle.vehicle_id.to_string()]).unwrap(),1);
        drop(db);
        let recovered = HubStore::initialize(root.path()).unwrap();
        assert_eq!(
            recovered
                .register_vehicle(&descriptor, 1300)
                .unwrap()
                .vehicle_id,
            vehicle.vehicle_id
        );
        assert!(!recovered.append_observation(&first, 1301).unwrap().inserted);
        assert!(
            recovered
                .append_observation(
                    &ObservationInput {
                        observed_at_ms: 1400,
                        ..first
                    },
                    1401
                )
                .unwrap()
                .inserted
        );
        assert_eq!(
            recovered.history_vehicle_for_source(&source, &key).unwrap(),
            Some(vehicle.vehicle_id)
        );
    }
    let rejected = VehicleDescriptor::new(owner.source_id, "a".repeat(257));
    assert!(matches!(
        store.register_vehicle(&rejected, 1500),
        Err(StoreError::IdentityTooLong { .. })
    ));
}

#[test]
fn long_source_keys_preserve_scope_and_require_an_exact_binding() {
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path()).unwrap();
    let key = "x".repeat(256);
    let first = SourceDescriptor::new("owner_api_compat", "first");
    let second = SourceDescriptor::new("owner_api_compat", "second");
    let create = |s: &SourceDescriptor| {
        let source = store.register_source(s, 1000).unwrap();
        let descriptor = VehicleDescriptor::new(source.source_id, key.clone());
        let vehicle = store.register_vehicle(&descriptor, 1100).unwrap();
        assert_eq!(
            store.history_vehicle_for_source(s, &key).unwrap(),
            Some(vehicle.vehicle_id)
        );
        (descriptor, vehicle.vehicle_id)
    };
    let (desc, a) = create(&first);
    let (_, b) = create(&second);
    assert_ne!(a, b);
    let db = store.open().unwrap();
    // An index hit alone must never grant another source or key a match.
    assert_eq!(db.execute("UPDATE vehicle_identity_aliases SET source_vehicle_key='different' WHERE alias_kind='source_key' AND vehicle_id=?1",[a.to_string()]).unwrap(),1);
    assert!(
        store
            .history_vehicle_for_source(&first, &key)
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .registered_vehicle_unchanged(&first, &desc)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        store.register_vehicle(&desc, 1200),
        Err(StoreError::VehicleIdentityConflict)
    ));
    assert_eq!(
        store.history_vehicle_for_source(&second, &key).unwrap(),
        Some(b)
    );
}

/// A store folder is not proof of an earlier import: only a committed head
/// of this source key and car is.
#[test]
fn a_committed_import_head_tells_a_repeat_from_a_first_import() {
    let temporary = crate::private_tempdir().unwrap();
    let data_dir = temporary.path().join("hub");
    let head = |key: &str, car| HubStore::has_committed_import_head(&data_dir, key, car).unwrap();
    assert!(!head("home-source", 7), "no store");
    let store = HubStore::initialize(&data_dir).unwrap();
    let source = store.register_import_source("home-source", 1, true).unwrap();
    assert!(!head("home-source", 7), "a failed first import leaves a store and a source");
    let connection = store.open().unwrap();
    connection.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
    connection
        .execute(
            "INSERT INTO import_projection_heads
                 (vehicle_id, source_id, base_snapshot_id, selected_car_id, head_sequence)
             VALUES ('vehicle', ?1, 'snapshot', 7, 0)",
            [source.source_id.to_string()],
        )
        .unwrap();
    drop(connection);
    assert!(head("home-source", 7));
    assert!(!head("home-source", 8), "another car");
    assert!(!head("other-source", 7), "another source");
}
