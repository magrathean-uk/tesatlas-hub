// SPDX-License-Identifier: AGPL-3.0-only

const TILE_DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn digest_rows(connection: &Connection) -> Vec<(String, String, i64)> {
    connection
        .prepare(
            "SELECT tile_name, sha256, recorded_at_ms FROM terrain_tile_digests ORDER BY tile_name",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn an_unrecorded_tile_has_no_digest_and_a_recorded_one_reads_back() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    assert_eq!(store.terrain_tile_digest("N51W001").unwrap(), None);

    store
        .record_terrain_tile_digest("N51W001", TILE_DIGEST, 1_234)
        .unwrap();

    assert_eq!(
        store.terrain_tile_digest("N51W001").unwrap(),
        Some(TerrainTileDigest {
            sha256: TILE_DIGEST.to_owned(),
            recorded_at_ms: 1_234
        })
    );
    assert_eq!(
        store.terrain_tile_digest("N52W001").unwrap(),
        None,
        "the digest belongs to its tile only"
    );
}

#[test]
fn malformed_tile_names_and_digests_are_refused_before_and_by_the_table() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    let uppercase = TILE_DIGEST.to_uppercase();
    let short = &TILE_DIGEST[..63];
    let long = format!("{TILE_DIGEST}0");
    let non_hex = format!("{}g", &TILE_DIGEST[..63]);

    for (name, digest, at) in [
        ("n51w001", TILE_DIGEST, 1),
        ("N51W01", TILE_DIGEST, 1),
        ("N91W001", TILE_DIGEST, 1),
        ("../N51W001", TILE_DIGEST, 1),
        ("N51W001", uppercase.as_str(), 1),
        ("N51W001", short, 1),
        ("N51W001", long.as_str(), 1),
        ("N51W001", non_hex.as_str(), 1),
        ("N51W001", TILE_DIGEST, -1),
    ] {
        assert!(
            matches!(
                store.record_terrain_tile_digest(name, digest, at),
                Err(StoreError::InvalidTerrainTileDigest)
            ),
            "{name} {digest} {at}"
        );
    }
    assert!(digest_rows(&store.open().unwrap()).is_empty());

    // The table enforces the same shapes for anything that bypasses the API.
    let connection = store.open().unwrap();
    for (name, digest) in [
        ("n51w001", TILE_DIGEST),
        ("N51W001", uppercase.as_str()),
        ("N51W001", short),
        ("N51W001", non_hex.as_str()),
    ] {
        assert!(
            connection
                .execute(
                    "INSERT INTO terrain_tile_digests(tile_name, sha256, recorded_at_ms)
                     VALUES (?1, ?2, 1)",
                    params![name, digest],
                )
                .is_err(),
            "{name} {digest}"
        );
    }
    assert!(
        connection
            .execute(
                "INSERT INTO terrain_tile_digests(tile_name, sha256, recorded_at_ms)
                 VALUES ('N51W001', ?1, -1)",
                params![TILE_DIGEST],
            )
            .is_err()
    );
}
