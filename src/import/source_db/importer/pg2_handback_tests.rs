// SPDX-License-Identifier: AGPL-3.0-only

//! PG-2: a handback plans its head with the stored rows its seam was planned
//! from. A collector tick that commits between the seam and the stage (a new
//! window opens and a drive in it closes) adds nothing to that head; the
//! tick's rows reach the next head. Synthetic data only.

use super::*;

// Always-on collection's seal, beside the window's tick here: what the
// collector stores reaches 1.4 clients with no window and no import.
// Linux only: on macOS the always-on controller keeps its gate shut.
#[cfg(not(target_os = "macos"))]
#[path = "always_on_handback_tests.rs"]
mod always_on;

/// A collector tick in a second window, still open: the window opens, then
/// one transaction stores and journals Hub drive `id` and a position of it,
/// without the publication gate and without publishing them.
pub(super) fn pg2_tick(connection: &mut rusqlite::Connection, vehicle: &str, id: i64) {
    let (start_ms, end_ms) = (T + 2 * HOUR, T + 2 * HOUR + 30 * MINUTE);
    connection
        .execute(
            "INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, sealed)
             VALUES (2, 'grant-2', ?1, NULL, '[]', 'open')",
            params![start_ms - 5 * MINUTE],
        )
        .expect("the second window opens");
    let mut drive = project_vehicle(&base_history(), CAR).expect("projection").snapshot.drives[0]
        .clone();
    drive.id = id;
    drive.start_date_ms = start_ms;
    drive.end_date_ms = end_ms;
    let drive = serde_json::to_string(&drive).expect("drive json");
    let mut position =
        crate::lifecycle::imported_position(&source_position(id, Some(id), start_ms + 15 * MINUTE));
    position.drive_id = Some(id);
    let position = serde_json::to_string(&position).expect("position json");
    let transaction = connection.transaction().expect("tick");
    for (entity, json) in [("drive", &drive), ("position", &position)] {
        let revision: i64 = transaction
            .query_row(
                "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1
                 RETURNING next_revision - 1",
                params![vehicle],
                |row| row.get(0),
            )
            .expect("revision");
        transaction
            .execute(
                "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
                    operation, payload_json, published, claimed_until_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'upsert', ?6, 0, 0)",
                params![vehicle, revision, entity, id, CAR, json],
            )
            .expect("mutation");
    }
    transaction
        .execute(
            "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
             VALUES (?1, ?2, ?3, ?4)",
            params![vehicle, id, CAR, drive],
        )
        .expect("Hub drive");
    transaction
        .execute(
            "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
             VALUES (?1, ?2, ?2, ?3, ?4)",
            params![vehicle, id, CAR, position],
        )
        .expect("Hub position");
    transaction.commit().expect("the tick commits");
}

#[test]
fn pg2_handback_head_holds_only_rows_its_seam_planned() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let (h1, h2) = collect(&fixture);

    // The tick lands after the handback's seam commits, before its stage
    // reads the store.
    let h4 = HUB_ID_BASE + 40;
    let mut collector = fixture.store.open().expect("collector connection");
    let vehicle = fixture.binding.vehicle_id.to_string();
    AFTER_HANDBACK_SEAM.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || pg2_tick(&mut collector, &vehicle, h4)));
    });
    let outcome = handback(&fixture);
    let ticked = AFTER_HANDBACK_SEAM.with(|hook| hook.borrow_mut().take().is_none());
    assert!(ticked, "the tick ran inside the handback");
    assert_eq!(outcome, published(PhysicalV3PublicationKind::Rotation));
    let first = PhysicalClient::bootstrap(&env, &fixture)
        .expect("an open window leaves the planned head served");
    assert_eq!(
        first.mirror.drives.keys().copied().collect::<Vec<_>>(),
        vec![10, h1, h2],
        "the tick's drive is not in a head its seam did not plan"
    );
    assert_eq!(
        first.mirror.positions,
        BTreeMap::from([
            (HUB_ID_BASE + 1, (Some(h1), T + 15 * MINUTE)),
            (HUB_ID_BASE + 2, (Some(h2), T + 55 * MINUTE)),
        ]),
        "nor its position"
    );

    // The window closes and its live sync is published: the next head
    // holds the tick's rows.
    fixture
        .store
        .open()
        .expect("catalogue")
        .execute(
            "UPDATE collection_coverage SET closed_at_ms = ?1, sealed = 'handback' WHERE seq = 2",
            params![T + 3 * HOUR],
        )
        .expect("the second window closes");
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        fixture.binding.vehicle_id,
    )
    .expect("live sync of the tick");
    assert_eq!(
        handback(&fixture),
        published(PhysicalV3PublicationKind::Rotation)
    );
    let next = PhysicalClient::bootstrap(&env, &fixture).expect("served after the window");
    assert_eq!(
        next.mirror.drives.keys().copied().collect::<Vec<_>>(),
        vec![10, h1, h2, h4]
    );
    assert_eq!(
        next.mirror.positions.get(&h4),
        Some(&(Some(h4), T + 2 * HOUR + 15 * MINUTE)),
        "the tick's position reaches the next head under its drive"
    );
}

#[test]
fn pg2_handback_conflict_on_one_vehicle_still_publishes_the_next() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let (h1, h2) = collect(&fixture);

    // A second vehicle with a kept stage, visited first, whose handback
    // meets a seam conflict.
    let first = Uuid::from_u128(1);
    assert!(first.to_string() < fixture.binding.vehicle_id.to_string());
    fixture
        .store
        .record_physical_v3_kept(
            &fixture.gate,
            first,
            Some(&crate::db::PhysicalV3Kept {
                stage: "a".repeat(64),
                source: "b".repeat(64),
                archive: None,
            }),
        )
        .expect("kept record");
    HANDBACK_CONFLICT_FOR.with(|conflict| conflict.set(Some(first)));
    let outcomes =
        publish_physical_after_handback(&fixture.store, &fixture.cursor_key, &fixture.gate);
    HANDBACK_CONFLICT_FOR.with(|conflict| conflict.set(None));

    let outcomes = outcomes.expect("one vehicle's conflict does not end the handback");
    assert_eq!(outcomes.len(), 2, "{outcomes:?}");
    assert_eq!(outcomes[0].0, first);
    assert!(
        matches!(outcomes[0].1, HandbackPhysicalOutcome::Withheld(_)),
        "the conflicting vehicle keeps its refusal: {outcomes:?}"
    );
    assert_eq!(
        outcomes[1],
        (
            fixture.binding.vehicle_id,
            published(PhysicalV3PublicationKind::Rotation)
        )
    );
    let served = PhysicalClient::bootstrap(&env, &fixture).expect("the next vehicle is served");
    assert_eq!(
        served.mirror.drives.keys().copied().collect::<Vec<_>>(),
        vec![10, h1, h2]
    );
}

#[test]
fn resumed_import_cannot_include_a_tick_that_its_seam_never_saw() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    collect(&fixture);
    let mut history = successor_history();
    history.drives.retain(|row| row.id != 12);
    history.positions.retain(|row| row.drive_id != Some(12));
    // Lose the in-memory capture after its lineage committed. Only the
    // durable intent and replay files are available on restart.
    drop(
        super::super::super::design_later_60::commit_captured_import(
            &fixture,
            root.path(),
            "reimport",
            &history,
            T + 3 * HOUR,
        ),
    );
    let h4 = HUB_ID_BASE + 40;
    let mut collector = fixture.store.open().expect("collector connection");
    let vehicle = fixture.binding.vehicle_id.to_string();
    AFTER_HANDBACK_SEAM.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || pg2_tick(&mut collector, &vehicle, h4)));
    });
    let resumed = resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate)
        .expect("resume the committed import");
    assert!(AFTER_HANDBACK_SEAM.with(|hook| hook.borrow_mut().take().is_none()));
    assert!(
        matches!(
            resumed.as_slice(),
            [(_, ImportPublicationOutcome::Finished(Some(_)))]
        ),
        "{resumed:?}"
    );
    let first = PhysicalClient::bootstrap(&env, &fixture).expect("the resumed head is served");
    assert!(
        !first.mirror.drives.contains_key(&h4),
        "a later drive leaked into the resumed head"
    );
    assert!(
        !first.mirror.positions.contains_key(&h4),
        "a later position leaked into the resumed head"
    );
    assert!(first.mirror.drives.contains_key(&10));
    fixture
        .store
        .open()
        .expect("catalogue")
        .execute(
            "UPDATE collection_coverage SET closed_at_ms = ?1, sealed = 'handback' WHERE seq = 2",
            params![T + 3 * HOUR],
        )
        .expect("close the second window");
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        fixture.binding.vehicle_id,
    )
    .expect("publish the tick");
    assert_eq!(
        handback(&fixture),
        published(PhysicalV3PublicationKind::Rotation)
    );
    let next = PhysicalClient::bootstrap(&env, &fixture).expect("serve the second handback");
    assert!(next.mirror.drives.contains_key(&h4));
    assert_eq!(
        next.mirror.positions.get(&h4),
        Some(&(Some(h4), T + 2 * HOUR + 15 * MINUTE))
    );
}

#[test]
fn pg2_handback_damaged_first_pack_still_serves_the_next_vehicle() {
    check_damaged_first_pack(false);
}

/// M08-T19: a pack of the current head whose bytes changed (same length)
/// fails the first state lookup's digest check of that head, before any
/// emission or comparison and as the last thing the run does; nothing is
/// published.
#[test]
fn handback_refuses_a_damaged_pack_of_the_current_head() {
    let (fixture, _root, env) = planned_then_refused(true);
    let head = current_snapshot(&fixture);
    let sha256: String = fixture
        .store
        .open()
        .expect("catalogue")
        .query_row(
            "SELECT sha256 FROM pending_physical_v3_packs WHERE snapshot_id = ?1 ORDER BY ordinal LIMIT 1",
            params![head.to_string()],
            |row| row.get(0),
        )
        .expect("a pack of the head");
    let path = fixture
        .store
        .packs_dir()
        .join("sha256")
        .join(format!("{sha256}.sqlite.zst"));
    let mut bytes = std::fs::read(&path).expect("pack");
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x55;
    let permissions = std::fs::metadata(&path)
        .expect("pack metadata")
        .permissions();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("writable");
    }
    std::fs::write(&path, &bytes).expect("damage the pack");
    std::fs::set_permissions(&path, permissions).expect("restore permissions");
    let damaged = sha256.clone();
    reset_check_counters();
    // The vehicle publisher must still return the exact integrity error.
    // Only the outer sweep translates this refusal to a per-vehicle outcome.
    let result = publish_vehicle_after_handback(
        &fixture.store,
        &fixture.cursor_key,
        &fixture.gate,
        fixture.binding.vehicle_id,
    );
    assert!(
        matches!(
            result,
            Err(SourceDbImportError::PhysicalPublication(
                crate::physical_publication::SourceDbPhysicalPublicationError::Store(
                    crate::db::StoreError::PhysicalV3AdmissionConflict
                )
            ))
        ),
        "a damaged pack of the current head is refused: {result:?}"
    );
    // The check this test names refused it: the first state lookup, before
    // any emission or comparison, hashed the damaged pack first and failed,
    // and nothing ran after it. Whether the damaged bytes would decompress
    // does not matter: no later reader runs.
    let log = crate::hub_pack::verifications();
    let failed: Vec<_> = log.iter().filter(|verification| !verification.ok).collect();
    assert_eq!(failed.len(), 1, "{log:#?}");
    assert_eq!(failed[0].place, "admission-pack-digest");
    assert_eq!(failed[0].object, damaged);
    let first_hash = log.iter().position(|verification| {
        verification.place == "admission-pack-digest" && verification.object == damaged
    });
    assert_eq!(
        first_hash,
        Some(log.len() - 1),
        "the first hash of that pack refused it, last: {log:#?}"
    );
    assert!(
        !log.iter().any(|verification| matches!(
            verification.place,
            "stage-emit" | "compare" | "context-copy" | "pack-decode" | "pack-reader"
        )),
        "no emission, comparison or pack read precedes the refusal: {log:#?}"
    );
    assert_eq!(current_snapshot(&fixture), head, "nothing is published");
    assert_eq!(
        handback(&fixture),
        HandbackPhysicalOutcome::Withheld("the current physical head failed admission".into())
    );
    assert_eq!(
        current_snapshot(&fixture),
        head,
        "a sweep also refuses the damaged pack"
    );
    assert_eq!(
        PhysicalClient::bootstrap(&env, &fixture).err(),
        Some(axum::http::StatusCode::NOT_ACCEPTABLE)
    );
}

#[test]
fn split_handback_damaged_first_pack_still_serves_the_next_vehicle() {
    check_damaged_first_pack(true);
}

fn check_damaged_first_pack(split: bool) {
    let mut fixture = fixture();
    let root = crate::private_tempdir().unwrap();
    let history = base_history();
    let healthy = publish_kept(&fixture, root.path(), "healthy", &history, None);
    let env = paired(&fixture);
    let store = &fixture.store;
    let first = Uuid::from_u128(1);
    assert!(first.to_string() < fixture.binding.vehicle_id.to_string());
    let account = store
        .register_source(
            &SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "first-car-source"),
            T,
        )
        .unwrap();
    store
        .register_vehicle_with_id(
            &VehicleDescriptor::new(account.source_id, CAR.to_string()),
            T,
            first,
        )
        .unwrap();
    let binding = ProjectionBinding {
        account_id: account.source_id,
        generation: account.generation,
        vehicle_id: first,
        ..fixture.binding.clone()
    };
    let projected = project_vehicle(&history, CAR).unwrap();
    let other = publish_physical_route(
        store,
        &fixture.cursor_key,
        binding,
        Some(history_stage(root.path(), "first", &history)),
        &fixture.gate,
        None,
        Some((&projected.snapshot.drives, &projected.snapshot.charges)),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        store.physical_v3_current_head_served(first).unwrap(),
        Some(true)
    );
    let (h1, h2) = collect(&fixture);
    let own = other
        .admission
        .manifest
        .chunks
        .iter()
        .find(|p| {
            !healthy
                .admission
                .manifest
                .chunks
                .iter()
                .any(|ok| ok.sha256 == p.sha256)
        })
        .expect("first vehicle pack");
    let path = store
        .packs_dir()
        .join("sha256")
        .join(format!("{}.sqlite.zst", own.sha256));
    std::fs::write(&path, b"truncated").expect("damage the first car only");
    let outcomes = if split {
        drop(fixture.gate);
        let lock = HandbackRunFile::open(fixture._temporary.path()).unwrap();
        let run = lock.try_acquire().unwrap().unwrap();
        let stop = std::sync::Arc::default();
        let clock = HandbackGateClock::new(&stop);
        let outcomes = publish_physical_handback(store, &fixture.cursor_key, &run, &clock);
        fixture.gate = store.try_acquire_publication_gate().unwrap();
        outcomes
    } else {
        publish_physical_after_handback(store, &fixture.cursor_key, &fixture.gate)
    }
    .expect("vehicle-local pack damage does not end handback");
    assert_eq!(outcomes.len(), 2);
    assert_eq!(outcomes[0].0, first);
    assert!(matches!(
        outcomes[0].1,
        HandbackPhysicalOutcome::Withheld(_)
    ));
    assert!(store.physical_v3_current_head_served(first).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"truncated");
    assert_eq!(
        outcomes[1],
        (
            fixture.binding.vehicle_id,
            published(PhysicalV3PublicationKind::Rotation)
        )
    );
    let served = PhysicalClient::bootstrap(&env, &fixture).expect("healthy vehicle served");
    assert_eq!(
        served.mirror.drives.keys().copied().collect::<Vec<_>>(),
        vec![10, h1, h2]
    );
}

/// A damaged pack of one vehicle's current head refuses that vehicle's
/// interrupted publication and keeps its intent. The resume that every import
/// and repair runs first still succeeds, so the other vehicles go on.
#[test]
fn a_damaged_pack_refuses_one_resumed_import_and_not_the_sweep() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    collect(&fixture);
    let mut history = successor_history();
    history.drives.retain(|row| row.id != 12);
    history.positions.retain(|row| row.drive_id != Some(12));
    drop(
        super::super::super::design_later_60::commit_captured_import(
            &fixture,
            root.path(),
            "reimport",
            &history,
            T + 3 * HOUR,
        ),
    );
    let head = current_snapshot(&fixture);
    let sha256: String = fixture
        .store
        .open()
        .expect("catalogue")
        .query_row(
            "SELECT sha256 FROM pending_physical_v3_packs WHERE snapshot_id = ?1 ORDER BY ordinal LIMIT 1",
            params![head.to_string()],
            |row| row.get(0),
        )
        .expect("a pack of the head");
    let path = fixture
        .store
        .packs_dir()
        .join("sha256")
        .join(format!("{sha256}.sqlite.zst"));
    std::fs::write(&path, b"truncated").expect("damage the pack");

    let resumed = resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate)
        .expect("one vehicle's damaged pack does not end the resume");
    assert!(
        matches!(
            resumed.as_slice(),
            [(vehicle, ImportPublicationOutcome::Refused(_))]
                if *vehicle == fixture.binding.vehicle_id
        ),
        "{resumed:?}"
    );
    assert_eq!(
        fixture.store.import_publication_intents().expect("intents").len(),
        1,
        "the refused publication keeps its intent"
    );
}
