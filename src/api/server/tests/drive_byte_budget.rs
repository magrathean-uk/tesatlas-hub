// SPDX-License-Identifier: AGPL-3.0-only

// External disposable public-API discriminator; coordinator owns compilation/run.
// Refuses an existing root. No raw SQL, listener, wire replacement, or live data.
// Dependencies: tesatlas-hub, axum, http-body-util, serde_json, tokio, tower, uuid.
// The direct PostgreSQL importer is traced separately, not executed by this probe.
use serde_json::json;
use uuid::Uuid;

const BUDGET: usize = 1_048_576;

#[test]
fn empty_and_unservable_single_drive_pages_are_bounded() {
    use crate::api::public_query::{PublicDrive, bounded_public_page};
    let vehicle = Uuid::new_v4();
    let cursor = |_: (i64, i64)| "cursor".to_owned();
    let empty = bounded_public_page(Vec::<PublicDrive>::new(), false, cursor)
        .unwrap()
        .unwrap();
    assert!(empty.items.is_empty());
    assert!(empty.next_cursor.is_none());
    let drive = serde_json::from_value::<crate::hub_pack::ProjectionDrive>(json!({
        "id":1,"car_id":1,"start_date_ms":1,"end_date_ms":2,"start_address":"x".repeat(BUDGET)
    }))
    .unwrap();
    assert!(
        bounded_public_page(
            vec![PublicDrive::from_projection(vehicle, drive)],
            false,
            cursor
        )
        .unwrap()
        .is_none()
    );
}
