// SPDX-License-Identifier: AGPL-3.0-only

// A car that answers is not absent: a list without it counts nothing while the car
// had a successful read or a stream frame since the previous list. Synthetic data
// only.

fn ue_driving_core() -> (Core, VehicleId) {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    assert_eq!(core.scheduler.due_vehicles(core.t0), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, core.t0);
    assert!(core.scheduler.streams_to_stop().is_empty());
    assert!(core.scheduler.should_start_stream(id));
    (core, id)
}

fn ue_empty_list(core: &mut Core, seconds: u64) {
    let at = core.at(seconds);
    ep_sync_clock(core, at);
    core.scheduler.accept_discovery(Vec::new(), at);
}

#[test]
fn a_driving_car_with_fresh_frames_survives_two_empty_lists() {
    let (mut core, id) = ue_driving_core();
    for (frame, list) in [(50, 100), (380, 400)] {
        let at = core.at(frame);
        ep_sync_clock(&core, at);
        assert!(core.scheduler.should_persist_stream_telemetry(id, None, at));
        ue_empty_list(&mut core, list);
    }
    let record = ep_record(&core, 1);
    assert_eq!(record.hold, VehicleHold::None);
    assert_eq!(record.missing_lists, 0);
    assert!(core.scheduler.streams_to_stop().is_empty(), "the stream stays");
    assert!(core.scheduler.should_start_stream(id));
}

#[test]
fn a_car_that_was_read_since_the_previous_list_is_not_absent() {
    let (mut core, id) = ue_driving_core();
    ue_empty_list(&mut core, 100);
    assert_eq!(ep_record(&core, 1).missing_lists, 1, "silent since the list at 0");
    let at = core.at(200);
    ep_sync_clock(&core, at);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, at);
    ue_empty_list(&mut core, 400);
    assert_eq!(ep_record(&core, 1).hold, VehicleHold::None);
    assert_eq!(ep_record(&core, 1).missing_lists, 0, "the absences start again");
    // Silent from here: two more lists remove it, as before.
    ue_empty_list(&mut core, 700);
    ue_empty_list(&mut core, 1_000);
    assert_eq!(ep_record(&core, 1).hold, VehicleHold::Removed);
    assert!(!core.scheduler.should_start_stream(id));
}
