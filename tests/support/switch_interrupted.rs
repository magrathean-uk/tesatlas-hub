// SPDX-License-Identifier: AGPL-3.0-only

//! The switch when something goes wrong in between: a take-over that is
//! refused because the recorder was still there, and a drive that is open when
//! the recorder is stopped.

use super::{History, Journey, LIMIT, Mode, SOURCE_REFRESH, ServeChild, Step, array, integer, tesla, text, wait_for};

/// Drive 1103 of car 101: the recorder writes it and finishes it.
pub(super) const ANOTHER_DRIVE: &str = "INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES
         (1103, 101, (now() AT TIME ZONE 'utc')::timestamp(0) - INTERVAL '10 minutes', 140.0);
     INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
         (1305, 101, 1103, (now() AT TIME ZONE 'utc')::timestamp(0) - INTERVAL '10 minutes', -38.022000, -15.003000, 140.0),
         (1306, 101, 1103, (now() AT TIME ZONE 'utc')::timestamp(0) - INTERVAL '5 minutes', -38.024000, -15.004000, 148.0);
     UPDATE public.drives SET end_date = start_date + INTERVAL '5 minutes', start_position_id = 1305,
         end_position_id = 1306, end_km = 148.0, distance = 8.0, duration_min = 5 WHERE id = 1103;";

/// Two more points of the fixture's open drive 1102, and its times moved to the
/// last minutes, as when an owner stops the recorder during a drive. The
/// odometer is that of the Tesla stand-in, 100 miles, in kilometres.
const OPEN_DRIVE: &str = "UPDATE public.drives SET start_date = (now() AT TIME ZONE 'utc')::timestamp(0) - INTERVAL '3 minutes',
         start_km = 159.8 WHERE id = 1102;
     UPDATE public.positions SET date = (SELECT start_date FROM public.drives WHERE id = 1102), odometer = 159.8
         WHERE id = 1303;
     INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         SELECT point.id, 101, 1102, drive.start_date + point.after, point.latitude, -15.004000, point.odometer
         FROM public.drives AS drive, (VALUES
             (1307, INTERVAL '1 minute', -38.025000, 160.3),
             (1308, INTERVAL '2 minutes', -38.028000, 160.7)) AS point (id, after, latitude, odometer)
         WHERE drive.id = 1102;";

impl Journey {
    /// Takes over while the database double still sees another client.
    fn take_over_refused_for_a_client(&self) {
        let login = std::fs::read(self.path("source-login.json")).expect("login double");
        self.private_file("source-login.json", br#"{"refusal":"source_still_running"}"#);
        let refused = self.take_over();
        assert!(!refused.status.success(), "{}", text(&refused.stdout));
        assert!(text(&refused.stderr).contains("source_still_running"), "{}", text(&refused.stderr));
        assert!(!text(&refused.stderr).contains(SOURCE_REFRESH));
        self.private_file("source-login.json", &login);
    }

    pub(super) fn serve_recording(&self) -> ServeChild {
        let serve = self.serve();
        self.open_window();
        wait_for("vehicle read", || self.tesla.reads() > 0, || self.log());
        serve
    }

    /// The times of the points of one drive, in order.
    fn points(&self, drive: &str) -> Vec<i64> {
        let car = self.one_car();
        let positions = self.get(&format!("/v1/vehicles/{car}/drives/{drive}/positions?limit=2048"));
        let mut times: Vec<i64> =
            array(&positions).iter().map(|point| integer(point, &["date_ms", "recorded_at_ms", "timestamp_ms"])).collect();
        times.sort_unstable();
        times
    }

    /// Stops the mirror with drive 1102 open and switches.
    fn switch_with_a_drive_open(&mut self) -> History {
        let (serve, first) = self.mirror_and_pair();
        serve.stop(LIMIT);
        self.recorder.psql("recorder", OPEN_DRIVE);
        self.switch();
        assert_eq!(first.counts(), (1, 1), "{first:?}");
        first
    }
}

/// The one drive that was open: listed once, beside the first, with the
/// recorder's three points.
fn the_open_drive(journey: &Journey, before: &History) -> (Vec<i64>, i64) {
    let after = journey.await_history("the drive that was open", 2, 1);
    after.keeps(before);
    let (id, drive) = after.new_drive(before);
    let points = journey.points(id);
    let started = integer(drive, &["start_date_ms", "started_at_ms"]);
    let recorders = [started, started + 60_000, started + 120_000];
    assert!(recorders.iter().all(|at| points.contains(at)), "a point of the recorder is lost: {points:?}");
    let mut once = points.clone();
    once.dedup();
    assert_eq!(once, points, "a point is there twice");
    (points, integer(drive, &["end_date_ms", "ended_at_ms"]))
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_a_refused_take_over_loses_no_drive() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();

    let step = Step::begin("R1 steps 3 and 4, then a take-over that is refused: the recorder wrote one more drive");
    journey.import();
    journey.fetch_routes();
    journey.configure(Mode::Records);
    journey.recorder.psql("recorder", ANOTHER_DRIVE);
    journey.take_over_refused_for_a_client();
    drop(step);

    let _step = Step::begin("R2 the history-only file again, then steps 3 to 5");
    journey.configure(Mode::Mirror);
    journey.switch();
    let serve = journey.serve_recording();
    let after = journey.history();
    assert_eq!(after.counts(), (mirrored.drives.len() + 1, mirrored.charges.len()), "{after:?}");
    after.keeps(&mirrored);
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_a_drive_open_at_the_switch_goes_on() {
    let mut journey = Journey::new();
    // The car is still driving at the Hub's first reading.
    journey.tesla.drive(true);
    let before = journey.switch_with_a_drive_open();

    let _step = Step::begin("O1 the Hub goes on with the open drive");
    let serve = journey.serve_recording();
    wait_for("reads of the drive", || journey.tesla.driven().len() >= 6, || journey.log());
    assert_eq!(journey.history(), before, "an open drive is not listed");
    let parked_at = tesla::now_ms();
    journey.tesla.drive(false);
    let (points, ended) = the_open_drive(&journey, &before);
    assert!(points.len() > 3, "the Hub added nothing: {points:?}");
    assert!(ended >= parked_at - 10_000, "ended at {ended}, before the car parked");
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_a_drive_open_at_the_switch_is_closed() {
    let mut journey = Journey::new();
    let before = journey.switch_with_a_drive_open();

    let _step = Step::begin("O2 the car is parked: the Hub closes the open drive");
    let serve = journey.serve_recording();
    the_open_drive(&journey, &before);
    let reads = journey.tesla.reads();
    wait_for("further reads", || journey.tesla.reads() >= reads + 3, || journey.log());
    the_open_drive(&journey, &before);
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}
