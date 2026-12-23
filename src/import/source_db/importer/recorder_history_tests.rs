// SPDX-License-Identifier: AGPL-3.0-only

//! A car that was never imported has its rows read in pages from one read
//! snapshot. The stage planned from the pages holds, byte for byte, what a
//! plan of the whole history held in memory gives.

use super::charges::hub_charges;
use super::seam_physical_route::history_stage;
use super::seam_repair_packs::hub_rows;
use super::*;
use crate::import::source_db::seam::{HubCoverage, SeamPackPlan, SeamPlan};

fn planned_digest(
    fixture: &Fixture,
    root: &std::path::Path,
    name: &str,
    hub: HubRows<'_>,
) -> Sha256Digest {
    let packs = SeamPackPlan::for_plan(&HubCoverage::default(), &SeamPlan::default());
    let mut stage = history_stage(root, name, &history(vec![], vec![]));
    let span = plan_physical_stage_from(&fixture.binding, stage.stage_mut(), &packs, hub)
        .expect("planned stage");
    assert_eq!(span, None, "the stage has no source rows");
    stage.stage().sealed_content_digest().expect("stage digest")
}

#[test]
fn a_recorder_history_read_in_pages_plans_the_stage_of_the_whole_history() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let vehicle = fixture.binding.vehicle_id;
    let id = |offset: i64| HUB_ID_BASE + offset;
    // More rows than one page of every kind, and positions whose id order is
    // not their time order.
    hub_charges(
        &fixture,
        (1, T, T + HOUR),
        &[
            (id(21), T + 7 * MINUTE, T + 9 * MINUTE),
            (id(22), T + 16 * MINUTE, T + 18 * MINUTE),
            (id(23), T + 40 * MINUTE, T + 50 * MINUTE),
        ],
        &[
            (id(31), id(21), T + 7 * MINUTE),
            (id(32), id(22), T + 16 * MINUTE),
            (id(33), id(23), T + 40 * MINUTE),
        ],
        &[(id(16), T + 41 * MINUTE)],
    );
    hub_rows(
        &fixture,
        &[
            (id(1), T, T + 5 * MINUTE),
            (id(2), T + 10 * MINUTE, T + 15 * MINUTE),
            (id(3), T + 20 * MINUTE, T + 25 * MINUTE),
        ],
        &[
            (id(11), id(1), T + 5 * MINUTE),
            (id(12), id(1), T),
            (id(13), id(2), T + 15 * MINUTE),
            (id(14), id(2), T + 10 * MINUTE),
            (id(15), id(3), T + 20 * MINUTE),
        ],
    );

    let whole = fixture.store.materialised_history(vehicle).expect("whole history");
    let held = crate::db::ImportSeamStoredRows {
        drives: whole.drives,
        charges: whole.charges,
        positions: whole.positions,
        charge_samples: whole.charge_samples,
    };
    let pages = fixture.store.open_recorder_history(vehicle).expect("recorder history");
    // Written after the snapshot opened: the pages must not mix two commits.
    hub_rows(&fixture, &[], &[(id(17), id(3), T + 21 * MINUTE)]);

    let mut read = Vec::new();
    pages
        .position_pages(|page| {
            assert!(page.len() <= 2, "a page holds {} rows", page.len());
            read.extend(page);
            Ok::<(), StoreError>(())
        })
        .expect("position pages");
    assert_eq!(read, held.positions);

    let expected = planned_digest(&fixture, root.path(), "held", HubRows::Held(&held));
    let paged = planned_digest(&fixture, root.path(), "paged", HubRows::Recorder(&pages));
    assert_eq!(paged, expected);
    drop(pages);

    let later = fixture.store.open_recorder_history(vehicle).expect("later history");
    let later = planned_digest(&fixture, root.path(), "later", HubRows::Recorder(&later));
    assert_ne!(later, expected, "the next head holds the later position");
}
