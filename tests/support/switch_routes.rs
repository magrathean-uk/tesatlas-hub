// SPDX-License-Identifier: AGPL-3.0-only

//! The routes of the imported drives. Only a history-only Hub reads them from
//! the recorder, and `migrate` stores none, so the drives of the last import
//! get theirs from a run of the mirror before the take-over.

use super::{Journey, LIMIT, Mode, SOURCE_REFRESH, Step, integer, interrupted, text, wait_for};

use serde_json::Value;

impl Journey {
    /// The counts `status` gives for the imported drives without a route.
    fn imported_routes(&self) -> Value {
        self.answer(&self.run(&["status"]))["vehicles"][0]["importedDriveRoutes"].clone()
    }

    /// Serves the history-only Hub until it holds the route of every imported
    /// drive, then stops it. Nothing writes to the recorder's database
    /// meanwhile, as when the recorder is stopped.
    pub(super) fn fetch_routes(&self) {
        let serve = self.serve();
        wait_for(
            "the routes of the last import",
            || {
                let status = self.answer(&self.run(&["status"]));
                status["vehicles"][0]["importedDriveRoutes"]["waiting"] == 0
                    && status["historyFreshness"]["outcome"] == "current"
            },
            || format!("{}\n{}", self.imported_routes(), self.log()),
        );
        serve.stop(LIMIT);
    }

    /// The latitudes of one drive's points, in the order of their times.
    fn latitudes(&self, drive: &str) -> Vec<f64> {
        let car = self.one_car();
        let positions = self.get(&format!("/v1/vehicles/{car}/drives/{drive}/positions?limit=2048"));
        let mut points: Vec<(i64, f64)> = super::array(&positions)
            .iter()
            .map(|point| {
                let at = integer(point, &["date_ms", "recorded_at_ms", "timestamp_ms"]);
                (at, point["latitude"].as_f64().unwrap_or_else(|| panic!("no latitude in {point}")))
            })
            .collect();
        points.sort_by_key(|point| point.0);
        points.into_iter().map(|point| point.1).collect()
    }
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_every_imported_drive_has_its_route_after_the_switch() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();
    journey.recorder.psql("recorder", interrupted::ANOTHER_DRIVE);
    journey.switch();

    let _step = Step::begin("P1 the recording Hub serves the route of every imported drive");
    let serve = journey.serve_recording();
    let history = journey.history();
    assert_eq!(history.counts(), (mirrored.drives.len() + 1, mirrored.charges.len()), "{history:?}");
    let recorders: [&[f64]; 3] = [&[-38.012, -38.015], &[-38.021, -38.026], &[-38.022, -38.024]];
    for (drive, points) in history.drives.keys().zip(recorders) {
        assert_eq!(journey.latitudes(drive), points, "drive {drive}");
    }
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_a_take_over_is_refused_while_routes_wait() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();

    let step = Step::begin("W1 the last import without the run that fetches its routes");
    journey.recorder.psql("recorder", interrupted::ANOTHER_DRIVE);
    journey.import();
    journey.configure(Mode::Records);
    let waiting = journey.imported_routes()["waiting"].as_u64().expect("a count");
    assert!(waiting > 0, "the drive of the last import has no route yet");
    drop(step);

    let step = Step::begin("W2 the take-over is refused and changes nothing");
    let before = journey.data_snapshot();
    let refused = journey.take_over();
    assert!(!refused.status.success(), "{}", text(&refused.stdout));
    assert!(text(&refused.stderr).contains("drive_routes_waiting"), "{}", text(&refused.stderr));
    assert!(!text(&refused.stderr).contains(SOURCE_REFRESH));
    assert!(journey.data_snapshot() == before, "a refused take-over changed the data folder");
    assert_eq!(journey.tesla.requests(), 0);
    drop(step);

    let step = Step::begin("W3 the owner goes on without the routes");
    let answer = journey.answer(&journey.take_over_with(&["--accept-missing-routes"]));
    assert_eq!(answer["status"], "taken_over", "{answer}");
    drop(step);

    let _step = Step::begin("W4 the drive of the last import stays without a route, and status counts it");
    let serve = journey.serve_recording();
    let history = journey.history();
    let (drive, _) = history.new_drive(&mirrored);
    let car = journey.one_car();
    let (status, body) = journey.fetch(&format!("/v1/vehicles/{car}/drives/{drive}/positions?limit=2048"));
    assert_eq!(status.as_u16(), 503, "{}", text(&body));
    assert_eq!(journey.imported_routes()["waiting"].as_u64(), Some(waiting));
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}
