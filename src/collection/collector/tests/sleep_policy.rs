// SPDX-License-Identifier: AGPL-3.0-only

// Spec tests of C3 part K4, sleep and suspend policy: CT21 to CT26 and CT32, plus
// tests of the rules the part owns (R29 to R35, R38, R41) that the spec tests do not
// name. Synthetic data only; the scheduler runs on a manual clock and no test
// touches the network.

/// A fresh Owner-wire scheduler whose car 1 was listed online at t0 and read once,
/// parked, at t0 (the first-contact read of R34 a).
fn first_read_parked(core: &mut Core) {
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    assert_eq!(core.scheduler.due_vehicles(core.t0), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, core.t0);
}

/// Advance the manual clock to `now` (both clocks together, as real time does).
fn clock_to(core: &Core, now: Instant) {
    let current = core.clock.mono_now();
    if now > current {
        core.clock.advance(now - current);
    }
}

/// `n` minutes after t0.
fn minutes(core: &Core, n: u64) -> Instant {
    core.at(n * 60)
}

// ---- CT21: sleep eligibility (R29, R30) ------------------------------------------

#[test]
fn ct21_sleep_eligibility_follows_the_use_table() {
    let eligible = |changes: &[(&str, &str, Value)]| {
        sleep_eligible_with_policy(&snapshot_with(changes), false)
    };
    // The snapshot of section 9 is parked and eligible.
    assert!(eligible(&[]));
    // Use: not eligible.
    for (label, changes) in [
        ("shift D", vec![("drive_state", "shift_state", json!("D"))]),
        ("speed 5, no gear", vec![("drive_state", "speed", json!(5))]),
        (
            "Charging",
            vec![("charge_state", "charging_state", json!("Charging"))],
        ),
        (
            "Starting",
            vec![("charge_state", "charging_state", json!("Starting"))],
        ),
        (
            "installing",
            vec![(
                "vehicle_state",
                "software_update",
                json!({"status": "installing"}),
            )],
        ),
        (
            "climate on, keeper off",
            vec![("climate_state", "is_climate_on", json!(true))],
        ),
        (
            "user present",
            vec![("vehicle_state", "is_user_present", json!(true))],
        ),
        (
            "remote start",
            vec![("vehicle_state", "remote_start", json!(true))],
        ),
        (
            "service mode with shift D",
            vec![
                ("vehicle_state", "service_mode", json!(true)),
                ("drive_state", "shift_state", json!("D")),
            ],
        ),
    ] {
        assert!(!eligible(&changes), "{label} is use");
    }
    // Climate on with no keeper field at all is use too.
    let mut fields = parked_fields();
    fields["climate_state"] = json!({"is_climate_on": true});
    assert!(!sleep_eligible_with_policy(
        &VehicleData::for_test(1, fields),
        false
    ));
    // Not use: eligible.
    for (label, changes) in [
        (
            "Stopped",
            vec![("charge_state", "charging_state", json!("Stopped"))],
        ),
        (
            "NoPower",
            vec![("charge_state", "charging_state", json!("NoPower"))],
        ),
        (
            "Complete",
            vec![("charge_state", "charging_state", json!("Complete"))],
        ),
        (
            "sentry on",
            vec![("vehicle_state", "sentry_mode", json!(true))],
        ),
        (
            "climate on, keeper dog",
            vec![
                ("climate_state", "is_climate_on", json!(true)),
                ("climate_state", "climate_keeper_mode", json!("dog")),
            ],
        ),
        (
            "climate on, keeper camp",
            vec![
                ("climate_state", "is_climate_on", json!(true)),
                ("climate_state", "climate_keeper_mode", json!("camp")),
            ],
        ),
        (
            "unlocked, policy off",
            vec![("vehicle_state", "locked", json!(false))],
        ),
        ("front door open", vec![("vehicle_state", "df", json!(1))]),
    ] {
        assert!(eligible(&changes), "{label} is not use");
    }
    // With the car's opt-in an unlocked car is in use.
    assert!(!sleep_eligible_with_policy(
        &snapshot_with(&[("vehicle_state", "locked", json!(false))]),
        true
    ));
    // The opt-in changes nothing for a locked car.
    assert!(sleep_eligible_with_policy(&snapshot_with(&[]), true));
    // The test-only form is the default policy.
    assert!(sleep_eligible(&snapshot_with(&[(
        "vehicle_state",
        "locked",
        json!(false)
    )])));
}

#[test]
fn climate_keeper_spellings_and_wrong_types_follow_r29() {
    let eligible_with_keeper = |keeper: Value| {
        sleep_eligible_with_policy(
            &snapshot_with(&[
                ("climate_state", "is_climate_on", json!(true)),
                ("climate_state", "climate_keeper_mode", keeper),
            ]),
            false,
        )
    };
    // "off" in any ASCII case, null and a wrong type read as no keeper: the cabin
    // is being conditioned for a drive, so it is use.
    for keeper in [
        json!("off"),
        json!("OFF"),
        json!("Off"),
        json!(null),
        json!(3),
    ] {
        assert!(!eligible_with_keeper(keeper.clone()), "{keeper}");
    }
    // Any other mode holds the cabin for hours, whatever its case.
    for keeper in [json!("dog"), json!("Camp"), json!("DOG"), json!("party")] {
        assert!(eligible_with_keeper(keeper.clone()), "{keeper}");
    }
    // A field of the wrong JSON type gives no evidence.
    for (group, key, value) in [
        ("climate_state", "is_climate_on", json!("true")),
        ("vehicle_state", "is_user_present", json!(1)),
        ("vehicle_state", "remote_start", json!("yes")),
        ("drive_state", "shift_state", json!(4)),
        ("drive_state", "speed", json!("5")),
        ("charge_state", "charging_state", json!(true)),
    ] {
        assert!(
            sleep_eligible_with_policy(&snapshot_with(&[(group, key, value.clone())]), false),
            "{group}.{key} = {value}"
        );
    }
    // The gear and charging spellings are C1 R40a's.
    assert!(!sleep_eligible_with_policy(
        &snapshot_with(&[("drive_state", "shift_state", json!("ShiftStateD"))]),
        false
    ));
    assert!(!sleep_eligible_with_policy(
        &snapshot_with(&[(
            "charge_state",
            "charging_state",
            json!("DetailedChargeStateCharging")
        )]),
        false
    ));
    // Gear P is a statement whatever the speed.
    assert!(sleep_eligible_with_policy(
        &snapshot_with(&[
            ("drive_state", "shift_state", json!("P")),
            ("drive_state", "speed", json!(5)),
        ]),
        false
    ));
    // An empty snapshot shows nothing.
    assert!(sleep_eligible_with_policy(
        &VehicleData::for_test(1, json!({})),
        false
    ));
}

#[test]
fn a_read_with_use_evidence_sets_last_in_use_and_one_without_does_not() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    assert_eq!(core.scheduler.vehicles[&id].last_in_use, None);
    let t = core.at(60);
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, false, t);
    assert_eq!(core.scheduler.vehicles[&id].last_in_use, Some(t));
    // Use evidence clears the idle window (R31).
    assert_eq!(core.scheduler.vehicles[&id].suspend_at, None);
    // The next read without use restarts the window from the last use, not from
    // now.
    let t2 = core.at(120);
    assert_eq!(core.scheduler.due_vehicles(t2), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t2);
    assert_eq!(
        core.scheduler.vehicles[&id].suspend_at,
        Some(core.at(60 + 15 * 60))
    );
}

// ---- CT22: the idle window and the suspension (R31 to R33) -----------------------

#[test]
fn ct22_the_idle_window_then_a_suspension_then_a_read_at_its_end() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    assert_eq!(
        core.scheduler.vehicles[&id].suspend_at,
        Some(minutes(&core, 15)),
        "no use is known, so the window runs from the first read"
    );
    // Reads at t0+60 s ... t0+14 min.
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        assert_eq!(core.scheduler.due_vehicles(t), vec![id], "minute {minute}");
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
    }
    // At t0+15 min the phase is Suspended until t0+45 min, with no read.
    let t15 = minutes(&core, 15);
    assert!(core.scheduler.due_vehicles(t15).is_empty());
    {
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Suspended);
        assert_eq!(record.suspended_until, Some(minutes(&core, 45)));
        assert_eq!(record.reason, "suspended_idle");
        assert_eq!(record.next_read_due, None);
        assert_eq!(record.suspend_at, None);
    }
    // Entering Suspended revokes the stream gate (R36).
    assert_eq!(core.scheduler.take_gate_revocations(), vec![id]);
    // State checks continue and say online; that is no ground for a read (R34).
    for (label, t) in [
        ("t0+15 min", t15),
        ("t0+30 min", minutes(&core, 30)),
        (
            "t0+44:59.999",
            minutes(&core, 45) - Duration::from_millis(1),
        ),
    ] {
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], t);
        assert!(core.scheduler.due_vehicles(t).is_empty(), "{label}");
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    }
    // At t0+45 min the car is still listed online: one read, not gated.
    let t45 = minutes(&core, 45);
    assert_eq!(core.scheduler.due_vehicles(t45), vec![id]);
    assert_eq!(
        core.scheduler.vehicles[&id].reason,
        "suspension_ended_still_online"
    );
    assert!(!core.scheduler.requires_live_stream_power_gate(id));
    // Parked: Suspended again at once until t0+75 min.
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t45);
    {
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Suspended);
        assert_eq!(record.suspended_until, Some(minutes(&core, 75)));
        assert_eq!(record.next_read_due, None);
    }
    assert!(
        core.scheduler
            .due_vehicles(minutes(&core, 75) - Duration::from_millis(1))
            .is_empty()
    );
    assert_eq!(
        core.scheduler.due_vehicles(minutes(&core, 75)),
        vec![id],
        "one read per suspension while the car stays online"
    );
}

#[test]
fn a_suspension_end_read_that_shows_use_leaves_suspended_for_online() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    // Idle window to its end.
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 15));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    let t45 = minutes(&core, 45);
    assert_eq!(core.scheduler.due_vehicles(t45), vec![id]);
    // Climate is on (use, keeper off): the car is Online again, with no idle
    // window while the use lasts.
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, false, t45);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Online);
    assert_eq!(record.reason, "use_evidence_snapshot");
    assert_eq!(record.suspend_at, None);
    assert_eq!(record.suspended_until, None);
    assert_eq!(record.next_read_due, Some(core.at(45 * 60 + 60)));
    // A session phase takes the car out of Suspended as well.
    let mut driving = Core::owner();
    first_read_parked(&mut driving);
    for minute in 1..=14 {
        let t = minutes(&driving, minute);
        driving.scheduler.due_vehicles(t);
        driving
            .scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    driving.scheduler.due_vehicles(minutes(&driving, 15));
    let t45 = minutes(&driving, 45);
    driving.scheduler.due_vehicles(t45);
    driving
        .scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, t45);
    assert_eq!(driving.scheduler.vehicles[&id].phase, PollPhase::Driving);
}

#[test]
fn the_suspension_end_of_a_car_not_reported_online_is_a_new_period_not_a_read() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 15));
    // Tesla reports a state this scheduler has no phase for: nothing is read on a
    // state that is not `online` (R38).
    core.scheduler.vehicles.get_mut(&id).unwrap().reported_state = Some("waking".to_owned());
    let t45 = minutes(&core, 45);
    assert!(core.scheduler.due_vehicles(t45).is_empty());
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(record.suspended_until, Some(minutes(&core, 75)));
}

// ---- CT23: asleep during a suspension ---------------------------------------------

#[test]
fn ct23_a_listed_asleep_ends_the_suspension_and_stops_the_stream() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    // The car is online with a stream wanted.
    assert!(core.scheduler.streams_to_stop().is_empty());
    assert!(core.scheduler.should_start_stream(id));
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 15));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    // A suspended car keeps its subscription (R28): the stream reveals use.
    clock_to(&core, minutes(&core, 15));
    assert!(core.scheduler.should_start_stream(id));
    assert!(core.scheduler.streams_to_stop().is_empty());
    // At t0+20 min the list says asleep.
    let t20 = minutes(&core, 20);
    clock_to(&core, t20);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], t20);
    {
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Asleep);
        assert_eq!(record.reason, "reported_asleep");
        assert_eq!(record.suspended_until, None);
        assert_eq!(record.next_read_due, None);
    }
    assert!(!core.scheduler.should_start_stream(id));
    assert_eq!(core.scheduler.streams_to_stop(), vec![id]);
    // Returned once.
    assert!(core.scheduler.streams_to_stop().is_empty());
    // No read until a later `online`.
    for seconds in [0, 30, 300, 1_800] {
        assert!(
            core.scheduler
                .due_vehicles(t20 + Duration::from_secs(seconds))
                .is_empty()
        );
    }
    // The later `online` is a wake read, not a suspension (the last wake read is
    // absent).
    let t30 = minutes(&core, 30);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t30);
    assert_eq!(core.scheduler.due_vehicles(t30), vec![id]);
}

// ---- CT24 and CT25: the wake read and its limit (R34 b, R35) ----------------------

/// The car is Asleep from the first list at t0, and the list says online at t1.
fn asleep_then_online(core: &mut Core, t1: Instant) {
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], core.t0);
    assert_eq!(
        core.scheduler.vehicles[&core_id(1)].phase,
        PollPhase::Asleep
    );
    clock_to(core, t1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t1);
}

#[test]
fn ct24_a_wake_read_with_a_healthy_stream_suspends_at_once() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
    assert_eq!(core.scheduler.vehicles[&id].reason, "wake_read");
    assert_eq!(core.scheduler.vehicles[&id].last_wake_read, Some(t1));
    // The stream is healthy when the parked result arrives.
    core.scheduler.stream_healthy(id, t1);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t1);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(
        record.suspended_until,
        Some(t1 + Duration::from_secs(30 * 60))
    );
    assert_eq!(record.suspend_at, None);
    assert_eq!(record.next_read_due, None);
    assert!(core.scheduler.take_gate_revocations().contains(&id));
}

#[test]
fn ct24_a_wake_read_without_a_stream_watches_for_five_minutes() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t1);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
    assert_eq!(
        core.scheduler.vehicles[&id].suspend_at,
        Some(t1 + K_WAKE_WATCH)
    );
    assert_eq!(K_WAKE_WATCH, Duration::from_secs(5 * 60));
    // Reads at t1+60 s ... t1+240 s.
    for seconds in [60, 120, 180, 240] {
        let t = t1 + Duration::from_secs(seconds);
        assert_eq!(core.scheduler.due_vehicles(t), vec![id], "{seconds} s");
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
    }
    // At t1+5 min the car is Suspended until t1+35 min, with no read.
    let t5 = t1 + Duration::from_secs(300);
    assert!(core.scheduler.due_vehicles(t5).is_empty());
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(
        record.suspended_until,
        Some(t1 + Duration::from_secs(35 * 60))
    );
}

#[test]
fn a_wake_read_that_shows_use_is_an_ordinary_read() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    core.scheduler.due_vehicles(t1);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, t1);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Driving);
    assert_eq!(record.suspend_at, None);
    assert_eq!(record.last_in_use, Some(t1));
    assert_eq!(record.next_read_due, Some(t1 + Duration::from_secs(10)));
    assert!(!record.wake_read_pending);
}

#[test]
fn ct25_a_wake_read_inside_the_suspension_length_is_limited() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
    core.scheduler.stream_healthy(id, t1);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t1);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    core.scheduler.take_gate_revocations();
    // The list says asleep at t1+2 min and online at t1+4 min: no read; Suspended
    // until t1+30 min.
    let t2 = t1 + Duration::from_secs(120);
    clock_to(&core, t2);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], t2);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Asleep);
    let t4 = t1 + Duration::from_secs(240);
    clock_to(&core, t4);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t4);
    assert!(core.scheduler.due_vehicles(t4).is_empty());
    {
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Suspended);
        assert_eq!(record.reason, "wake_read_limited");
        assert_eq!(
            record.suspended_until,
            Some(t1 + Duration::from_secs(30 * 60))
        );
        assert_eq!(
            record.last_wake_read,
            Some(t1),
            "the limit counts wake reads only"
        );
    }
    // Entering Suspended revokes the gate.
    assert_eq!(core.scheduler.take_gate_revocations(), vec![id]);
    // At t1+30 min the car is still online: one read.
    let t30 = t1 + Duration::from_secs(30 * 60);
    assert_eq!(core.scheduler.due_vehicles(t30), vec![id]);
    assert_eq!(
        core.scheduler.vehicles[&id].reason,
        "suspension_ended_still_online"
    );
}

#[test]
fn only_confirmed_sleep_can_rearm_an_idle_direct_recorder_on_a_fresh_wake() {
    use crate::config::CollectorMode;
    for (case, mode, continuous, read) in [
        ("list", CollectorMode::Legacy, true, true),
        ("record", CollectorMode::Legacy, true, true),
        ("short", CollectorMode::Legacy, true, false),
        ("unconfirmed", CollectorMode::Legacy, true, false),
        ("offline", CollectorMode::Legacy, true, false),
        ("windowed", CollectorMode::Legacy, false, false),
        ("custom", CollectorMode::Provider, true, false),
    ] {
        let mut core = Core::owner();
        core.scheduler.mode = mode;
        core.scheduler.continuous_recording = continuous;
        core.scheduler.timing.state_other = Duration::from_secs(2);
        core.scheduler.timing.state_suspended = Duration::from_secs(45);
        let id = core_id(1);
        let t1 = core.at(600);
        asleep_then_online(&mut core, t1);
        assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
        core.scheduler.stream_healthy(id, t1);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t1);
        let mut reports = vec![(10, "asleep")];
        if case != "unconfirmed" {
            reports.push((if case == "short" { 54 } else { 55 }, "asleep"));
        }
        if case == "offline" {
            reports.push((58, "offline"));
        }
        reports.push((120, "online"));
        for (seconds, state) in reports {
            let now = t1 + Duration::from_secs(seconds);
            clock_to(&core, now);
            if case == "record" {
                core.scheduler
                    .accept_vehicle_state(id, state.to_owned(), now);
            } else {
                core.scheduler
                    .accept_discovery(vec![core_vehicle(1, state)], now);
            }
            let expected = if read && state == "online" {
                vec![id]
            } else {
                vec![]
            };
            assert_eq!(core.scheduler.due_vehicles(now), expected, "{case} {state}");
            if state == "online" {
                assert_eq!(
                    core.scheduler.vehicles[&id].reason,
                    if read {
                        "wake_read"
                    } else {
                        "wake_read_limited"
                    }
                );
                assert!(core.scheduler.due_vehicles(now).is_empty());
            }
        }
    }
}

#[test]
fn continuous_recorder_rechecks_a_fresh_wake_after_a_confirmed_drive_or_charge() {
    // A parked stream can show zero power throughout a charge. The next
    // independent wake must get a snapshot, even inside the idle guard.
    for (phase, mode, continuous, expect_read) in [
        (
            PollPhase::Charging,
            crate::config::CollectorMode::Legacy,
            true,
            true,
        ),
        (
            PollPhase::Driving,
            crate::config::CollectorMode::Legacy,
            true,
            true,
        ),
        (
            PollPhase::Updating,
            crate::config::CollectorMode::Legacy,
            true,
            false,
        ),
        (
            PollPhase::Charging,
            crate::config::CollectorMode::Legacy,
            false,
            false,
        ),
        (
            PollPhase::Charging,
            crate::config::CollectorMode::Provider,
            true,
            false,
        ),
    ] {
        let mut core = Core::owner();
        core.scheduler.continuous_recording = continuous;
        core.scheduler.mode = mode;
        let id = core_id(1);
        let t1 = core.at(600);
        asleep_then_online(&mut core, t1);
        assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
        core.scheduler.vehicle_succeeded(id, phase, false, t1);
        let end = t1 + Duration::from_secs(60);
        clock_to(&core, end);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, end);
        for (seconds, state) in [(90, "asleep"), (160, "online")] {
            let now = t1 + Duration::from_secs(seconds);
            clock_to(&core, now);
            core.scheduler
                .accept_discovery(vec![core_vehicle(1, state)], now);
            let expected = expect_read && state == "online";
            let due = core.scheduler.due_vehicles(now);
            assert_eq!(
                due,
                if expected { vec![id] } else { vec![] },
                "{phase:?} {mode:?} {continuous} {state}"
            );
            if expected {
                assert_eq!(core.scheduler.vehicles[&id].reason, "wake_read");
                core.scheduler.stream_healthy(id, now);
                core.scheduler
                    .vehicle_succeeded(id, PollPhase::Online, true, now);
                assert_eq!(core.scheduler.vehicles[&id].last_wake_read, Some(now));
            }
        }
        // One idle response reinstates the bound. Repeated flaps stay quiet.
        for (seconds, state) in [(200, "asleep"), (280, "online")] {
            let now = t1 + Duration::from_secs(seconds);
            clock_to(&core, now);
            core.scheduler
                .accept_discovery(vec![core_vehicle(1, state)], now);
            assert!(core.scheduler.due_vehicles(now).is_empty());
        }
        assert_eq!(core.scheduler.vehicles[&id].reason, "wake_read_limited");
    }
}

#[test]
fn a_wake_read_proving_motion_brings_forward_only_the_first_stream_start() {
    for case in [
        "windowed", "provider", "offline", "idle", "charge", "retry", "hold", "disabled", "driving",
    ] {
        let mut core = Core::owner();
        core.scheduler.continuous_recording = case != "windowed";
        if case == "provider" {
            core.scheduler.mode = crate::config::CollectorMode::Provider;
        }
        let id = core_id(1);
        let now = core.at(600);
        if case == "offline" {
            core.scheduler
                .accept_discovery(vec![core_vehicle(1, "offline")], core.t0);
            clock_to(&core, now);
            core.scheduler
                .accept_discovery(vec![core_vehicle(1, "online")], now);
        } else {
            asleep_then_online(&mut core, now);
        }
        assert!(!core.scheduler.take_wake_stream_start(id), "{case}");
        assert_eq!(core.scheduler.due_vehicles(now), vec![id], "{case}");
        let phase = match case {
            "idle" => PollPhase::Online,
            "charge" => PollPhase::Charging,
            _ => PollPhase::Driving,
        };
        core.scheduler
            .vehicle_succeeded(id, phase, case == "idle", now);
        let vehicle = core.scheduler.vehicles.get_mut(&id).unwrap();
        match case {
            "retry" => vehicle.stream.task_failures = 1,
            "hold" => vehicle.hold = VehicleHold::Service,
            "disabled" => vehicle.settings.use_streaming_api = false,
            _ => {}
        }
        let due = vehicle.next_read_due;
        assert_eq!(
            core.scheduler.take_wake_stream_start(id),
            case == "driving",
            "{case}"
        );
        let vehicle = core.scheduler.vehicles.get_mut(&id).unwrap();
        vehicle.stream.task_failures = 0;
        vehicle.hold = VehicleHold::None;
        vehicle.settings.use_streaming_api = true;
        assert_eq!(vehicle.next_read_due, due);
        assert!(!core.scheduler.take_wake_stream_start(id), "{case}");
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Driving, false, now);
        assert!(!core.scheduler.take_wake_stream_start(id), "{case}");
    }
}

#[test]
fn continuous_recorder_shortens_a_single_stream_start_only_on_a_read_limited_wake() {
    for case in [
        "wake", "offline", "windowed", "provider", "retry", "service", "disabled",
    ] {
        let mut core = Core::owner();
        core.scheduler.continuous_recording = case != "windowed";
        if case == "provider" {
            core.scheduler.mode = crate::config::CollectorMode::Provider;
        }
        let id = core_id(1);
        let t1 = core.at(600);
        asleep_then_online(&mut core, t1);
        assert!(!core.scheduler.take_wake_stream_start(id));
        assert_eq!(core.scheduler.due_vehicles(t1), vec![id]);
        core.scheduler.stream_healthy(id, t1);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t1);
        let sleep = t1 + Duration::from_secs(120);
        let state = if case == "offline" {
            "offline"
        } else {
            "asleep"
        };
        clock_to(&core, sleep);
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, state)], sleep);
        let now = sleep + Duration::from_secs(120);
        clock_to(&core, now);
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], now);
        assert_eq!(
            core.scheduler.vehicles[&id].reason, "wake_read_limited",
            "{case}"
        );
        assert!(core.scheduler.due_vehicles(now).is_empty());
        let vehicle = core.scheduler.vehicles.get_mut(&id).unwrap();
        match case {
            "retry" => vehicle.stream.task_failures = 1,
            "service" => vehicle.hold = VehicleHold::Service,
            "disabled" => vehicle.settings.use_streaming_api = false,
            _ => {}
        }
        assert_eq!(
            core.scheduler.take_wake_stream_start(id),
            case == "wake",
            "{case}"
        );
        let vehicle = core.scheduler.vehicles.get_mut(&id).unwrap();
        vehicle.stream.task_failures = 0;
        vehicle.hold = VehicleHold::None;
        vehicle.settings.use_streaming_api = true;
        assert!(!core.scheduler.take_wake_stream_start(id), "{case}");
        assert!(core.scheduler.due_vehicles(now).is_empty());
    }
}

#[test]
fn ct25_stream_evidence_still_triggers_a_gated_read_inside_the_limit() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    core.scheduler.due_vehicles(t1);
    core.scheduler.stream_healthy(id, t1);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t1);
    let t2 = t1 + Duration::from_secs(120);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], t2);
    let t4 = t1 + Duration::from_secs(240);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t4);
    assert_eq!(core.scheduler.vehicles[&id].reason, "wake_read_limited");
    // A motion frame at t1+6 min.
    let t6 = t1 + Duration::from_secs(360);
    core.scheduler
        .schedule_stream_evidence(id, Some("D"), Some(12.0), Some(30), t6);
    assert!(core.scheduler.requires_live_stream_power_gate(id));
    assert_eq!(core.scheduler.due_vehicles(t6), vec![id]);
}

#[test]
fn a_wake_read_after_the_suspension_length_is_allowed_again() {
    let id = core_id(1);
    // 29:59.999 after the wake read: limited. Exactly 30 min: allowed.
    for (offset_ms, allowed) in [(30 * 60 * 1000 - 1, false), (30 * 60 * 1000, true)] {
        let mut sibling = Core::owner();
        let t1 = sibling.at(600);
        asleep_then_online(&mut sibling, t1);
        sibling.scheduler.due_vehicles(t1);
        sibling.scheduler.stream_healthy(id, t1);
        sibling
            .scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t1);
        let t2 = t1 + Duration::from_secs(60);
        sibling
            .scheduler
            .accept_discovery(vec![core_vehicle(1, "asleep")], t2);
        let t = t1 + Duration::from_millis(offset_ms);
        clock_to(&sibling, t);
        sibling
            .scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], t);
        assert_eq!(
            sibling.scheduler.vehicles[&id].wake_read_pending, allowed,
            "{offset_ms} ms after the last wake read"
        );
        assert_eq!(
            sibling.scheduler.vehicles[&id].phase,
            if allowed {
                PollPhase::Asleep
            } else {
                PollPhase::Suspended
            }
        );
    }
}

#[test]
fn a_car_returning_online_from_a_dead_zone_mid_session_is_read_at_once() {
    // R34 (e): the car was Driving, the list said offline, and it comes back:
    // one read at once, without the wake-read limit (a wake read happened a minute
    // ago).
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    core.scheduler.due_vehicles(t1);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, t1);
    let t2 = t1 + Duration::from_secs(10);
    core.scheduler.due_vehicles(t2);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, t2);
    let t3 = t2 + Duration::from_secs(5);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "offline")], t3);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Offline);
    assert!(core.scheduler.vehicles[&id].offline_from_session);
    let t4 = t3 + Duration::from_secs(30);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t4);
    assert_eq!(core.scheduler.due_vehicles(t4), vec![id]);
    assert_eq!(core.scheduler.vehicles[&id].reason, "session_return");
    assert_ne!(
        core.scheduler.vehicles[&id].last_wake_read,
        Some(t4),
        "a session return is not a wake read"
    );
}

#[test]
fn an_offline_car_that_was_not_in_a_session_gets_a_wake_read() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "offline")], core.t0);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Offline);
    assert!(!core.scheduler.vehicles[&id].offline_from_session);
    let t = core.at(30);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t);
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    assert_eq!(core.scheduler.vehicles[&id].reason, "wake_read");
    assert!(core.scheduler.vehicles[&id].wake_read_pending);
}

#[test]
fn a_second_list_online_does_not_repeat_the_wake_read_and_asleep_withdraws_it() {
    let mut core = Core::owner();
    let id = core_id(1);
    let t1 = core.at(600);
    asleep_then_online(&mut core, t1);
    // The read is due but not yet sent; a second list online changes nothing.
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t1 + Duration::from_secs(1));
    assert_eq!(core.scheduler.vehicles[&id].next_read_due, Some(t1));
    assert_eq!(core.scheduler.vehicles[&id].last_wake_read, Some(t1));
    // The list says asleep again before the read went out: no read on an asleep
    // car (R38).
    let t2 = t1 + Duration::from_secs(2);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], t2);
    assert!(core.scheduler.due_vehicles(t2).is_empty());
    assert_eq!(core.scheduler.vehicles[&id].next_read_due, None);
    assert!(!core.scheduler.vehicles[&id].wake_read_pending);
}

// ---- CT26: a car listed online while Suspended is never read for that ----------------

#[test]
fn ct26_lists_saying_online_never_make_a_read_while_suspended() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 15));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    // Lists every 30 s for 29 minutes: zero reads.
    let mut reads = 0;
    for step in 0..=58u64 {
        let t = minutes(&core, 15) + Duration::from_secs(30 * step);
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], t);
        reads += core.scheduler.due_vehicles(t).len();
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    }
    assert_eq!(reads, 0);
}

// ---- R38: never wake, never command --------------------------------------------------

#[test]
fn no_read_is_due_for_a_car_that_tesla_does_not_list_online() {
    // Walk the scheduler through every way a read can become due and check that a
    // car whose latest list or record says asleep or offline is never among them
    // (R38), except the stream-evidence and session-return grounds the rule names.
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], core.t0);
    for seconds in [0, 30, 60, 600, 3_600] {
        let t = core.at(seconds);
        clock_to(&core, t);
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "asleep")], t);
        assert!(core.scheduler.due_vehicles(t).is_empty(), "{seconds} s");
    }
    let mut offline = Core::owner();
    offline
        .scheduler
        .accept_discovery(vec![core_vehicle(1, "offline")], offline.t0);
    for seconds in [0, 30, 60, 600, 3_600] {
        let t = offline.at(seconds);
        offline
            .scheduler
            .accept_discovery(vec![core_vehicle(1, "offline")], t);
        assert!(offline.scheduler.due_vehicles(t).is_empty(), "{seconds} s");
    }
    assert_eq!(offline.scheduler.vehicles[&id].phase, PollPhase::Offline);
}

// ---- R41 and CT32: an install that never ends -------------------------------------------

#[test]
fn ct32_an_install_that_stays_silent_for_two_hours_goes_offline() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    core.scheduler.due_vehicles(core.t0);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Updating, false, core.t0);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Updating);
    assert_eq!(K_UPDATE_STALE, Duration::from_secs(2 * 60 * 60));
    // Every read gets 408 (the car disconnects during an install). The Updating
    // interval is 120 s.
    let error = CollectorError::OwnerApi(OwnerApiError::HttpStatus(408));
    let mut t = core.t0;
    loop {
        let next = core.scheduler.vehicles[&id]
            .next_read_due
            .expect("an install is read on its interval");
        assert_eq!(next, t + Duration::from_secs(120));
        t = next;
        if t >= core.at(2 * 60 * 60) {
            break;
        }
        assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
        core.scheduler.vehicle_failed_for_error(id, &error, t);
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(
            record.consecutive_failures, 0,
            "a 408 while Updating is no failure"
        );
        assert_eq!(record.last_error, None);
        assert_eq!(record.phase, PollPhase::Updating);
    }
    // Just before two hours the phase is still Updating; at two hours it is
    // Offline and reads stop.
    let just_before = core.at(2 * 60 * 60) - Duration::from_millis(1);
    assert!(core.scheduler.due_vehicles(just_before).is_empty());
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Updating);
    let end = core.at(2 * 60 * 60);
    assert!(core.scheduler.due_vehicles(end).is_empty());
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Offline);
    assert_eq!(record.reason, "update_stale");
    assert_eq!(record.next_read_due, None);
    // State checks continue (the list interval of an Offline car).
    assert!(core.scheduler.discovery_due(end + Duration::from_secs(30)));
}

#[test]
fn a_successful_read_during_an_install_restarts_the_stale_clock() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    core.scheduler.due_vehicles(core.t0);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Updating, false, core.t0);
    // A read succeeds at 1 h 50 min.
    let t = core.at(110 * 60);
    core.scheduler.due_vehicles(t);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Updating, false, t);
    // Two hours after the start the install is not stale.
    let two_hours = core.at(2 * 60 * 60);
    core.scheduler.due_vehicles(two_hours);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Updating);
    // Two hours after that read it is.
    let stale = t + K_UPDATE_STALE;
    core.scheduler.due_vehicles(stale);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Offline);
}

#[test]
fn the_stale_install_deadline_is_a_due_time_of_the_loop() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    core.scheduler.due_vehicles(core.t0);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Updating, false, core.t0);
    assert_eq!(
        core.scheduler.vehicles[&id].update_stale_deadline(),
        Some(core.t0 + K_UPDATE_STALE)
    );
    // A car in any other phase has none.
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, core.t0);
    assert_eq!(core.scheduler.vehicles[&id].update_stale_deadline(), None);
}

// ---- Gated reads that fail, and 408 outside an install ------------------------------------

#[test]
fn a_gated_read_the_gate_refused_is_no_failure_and_leaves_the_car_suspended() {
    let mut core = suspended_core();
    let id = core_id(1);
    let t = core.at(20 * 60);
    clock_to(&core, t);
    core.scheduler
        .schedule_stream_evidence(id, Some("D"), Some(12.0), None, t);
    assert!(core.scheduler.requires_live_stream_power_gate(id));
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    let refused = CollectorError::OwnerApi(OwnerApiError::StreamPowerNotConfirmed);
    core.scheduler.vehicle_failed_for_error(id, &refused, t);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(record.consecutive_failures, 0);
    assert_eq!(record.last_error, None);
    assert_eq!(record.first_failure, None);
    assert!(!record.in_flight);
    assert_eq!(record.next_read_due, None);
    assert!(!core.scheduler.requires_live_stream_power_gate(id));
    assert!(
        core.scheduler
            .due_vehicles(t + Duration::from_secs(600))
            .is_empty()
    );
    // The same refusal wrapped by the credential unit's error is recognised too.
    assert!(is_stream_power_not_confirmed(
        &CollectorError::OwnerApiAuth(OwnerApiAuthError::Owner(
            OwnerApiError::StreamPowerNotConfirmed
        ))
    ));
    assert!(!is_stream_power_not_confirmed(&CollectorError::OwnerApi(
        OwnerApiError::Transport
    )));
}

/// Car 1 first-contacted at t0 and read parked on its way into Suspended at
/// t0 + 15 min, with a stream wanted.
fn suspended_core() -> Core {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    for minute in 1..=14 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 15));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    core.scheduler.take_gate_revocations();
    core
}

#[test]
fn a_failed_gated_read_after_motion_still_makes_the_car_driving() {
    let mut core = suspended_core();
    let id = core_id(1);
    let t = core.at(20 * 60);
    core.scheduler
        .schedule_stream_evidence(id, Some("D"), Some(12.0), None, t);
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    // The read was sent and Tesla answered 503: the car is moving, so it is
    // Driving, with the Driving back-off.
    let error = CollectorError::OwnerApi(OwnerApiError::HttpStatus(503));
    core.scheduler.vehicle_failed_for_error(id, &error, t);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Driving);
    assert_eq!(record.consecutive_failures, 1);
    assert_eq!(record.next_read_due, Some(t + Duration::from_secs(10)));
}

#[test]
fn a_suspended_car_gets_no_timed_read_after_a_failed_gated_power_read() {
    let mut core = suspended_core();
    let id = core_id(1);
    let t = core.at(20 * 60);
    core.scheduler
        .schedule_stream_evidence(id, Some("P"), Some(0.0), Some(-7), t);
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    let error = CollectorError::OwnerApi(OwnerApiError::HttpStatus(503));
    core.scheduler.vehicle_failed_for_error(id, &error, t);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(record.consecutive_failures, 1);
    assert_eq!(
        record.next_read_due, None,
        "a Suspended car has no timed read"
    );
    // Until the suspension ends at t0 + 45 min, nothing is due.
    assert!(
        core.scheduler
            .due_vehicles(t + Duration::from_secs(600))
            .is_empty()
    );
    assert_eq!(
        core.scheduler.due_vehicles(core.at(45 * 60)),
        vec![id],
        "the read at the end of the suspension"
    );
}

#[test]
fn a_gated_read_that_shows_no_use_starts_a_new_suspension() {
    let mut core = suspended_core();
    let id = core_id(1);
    let t = core.at(20 * 60);
    core.scheduler
        .schedule_stream_evidence(id, Some("P"), Some(0.0), Some(-7), t);
    assert_eq!(core.scheduler.due_vehicles(t), vec![id]);
    // The read classifies the power as nothing the Hub polls for.
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(
        record.suspended_until,
        Some(t + Duration::from_secs(30 * 60))
    );
    assert_eq!(record.next_read_due, None);
    assert!(record.gated_read.is_none());
    assert_eq!(core.scheduler.take_gate_revocations(), vec![id]);
}

// ---- Settings and the suspension (R61, R62) -----------------------------------------------

#[test]
fn the_idle_window_and_suspension_follow_the_cars_own_settings() {
    let mut core = Core::owner();
    let id = core_id(1);
    let mut vehicle = core_vehicle(1, "online");
    vehicle.settings.suspend_after_idle_min = 5;
    vehicle.settings.suspend_min = 12;
    core.scheduler.accept_discovery(vec![vehicle], core.t0);
    core.scheduler.due_vehicles(core.t0);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, core.t0);
    assert_eq!(
        core.scheduler.vehicles[&id].suspend_at,
        Some(core.at(5 * 60))
    );
    for minute in 1..=4 {
        let t = minutes(&core, minute);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    core.scheduler.due_vehicles(minutes(&core, 5));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    assert_eq!(
        core.scheduler.vehicles[&id].suspended_until,
        Some(core.at(17 * 60))
    );
}

#[test]
fn a_held_or_disabled_car_has_no_idle_window_or_suspension_timer() {
    let mut core = Core::owner();
    let id = core_id(1);
    first_read_parked(&mut core);
    core.scheduler.vehicles.get_mut(&id).unwrap().hold =
        VehicleHold::Paused(PauseReason::PersistentFailure);
    // The window's end passes: a held car is not timed (R51), so nothing changes.
    core.scheduler.due_vehicles(minutes(&core, 20));
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
}

#[test]
fn the_k4_constants_have_the_values_the_spec_gives() {
    assert_eq!(K_WAKE_WATCH, Duration::from_secs(300));
    assert_eq!(K_UPDATE_STALE, Duration::from_secs(7_200));
    assert_eq!(K_STREAM_POWER_KW, 1);
    assert_eq!(K_STREAM_RESTART_BASE, Duration::from_secs(30));
    assert_eq!(K_STREAM_RESTART_MAX, Duration::from_secs(300));
    assert_eq!(K_STREAM_EVENT_CAPACITY, 40);
}

// ---- CT59, second half -----------------------------------------------------------

/// CT59: the filter that provider bodies pass through keeps every field the phase
/// and sleep rules read, so the classifiers answer the same on the filtered
/// snapshot as on the body's own fields (C3 R15, R23, R29).
#[test]
fn ct59_the_classifiers_answer_the_same_on_the_allow_listed_snapshot() {
    let driving = json!({
        "vehicle_id": 7,
        "state": "online",
        "drive_state": {
            "shift_state": "D", "speed": 42, "power": 11,
            "latitude": 51.5, "longitude": -0.12,
            "timestamp": 1_800_000_000_123_i64
        },
        "charge_state": {"charging_state": "Disconnected", "timestamp": 1_800_000_000_100_i64},
        "climate_state": {"is_climate_on": false, "climate_keeper_mode": "off"},
        "vehicle_state": {
            "locked": true, "is_user_present": true, "sentry_mode": false,
            "remote_start": false, "software_update": {"status": ""}
        },
        "vehicle_config": {"car_type": "model3"}
    });
    let parked_unlocked = json!({
        "vehicle_id": 7,
        "state": "online",
        "drive_state": {"shift_state": null, "speed": null, "power": 0},
        "charge_state": {"charging_state": "Disconnected"},
        "climate_state": {"is_climate_on": false, "climate_keeper_mode": "off"},
        "vehicle_state": {
            "locked": false, "is_user_present": false, "sentry_mode": false,
            "remote_start": false, "software_update": {"status": ""}
        }
    });
    let charging = json!({
        "vehicle_id": 7,
        "state": "online",
        "drive_state": {"shift_state": "P", "speed": null, "power": -11, "timestamp": 1_800_000_000_000_i64},
        "charge_state": {"charging_state": "Charging", "timestamp": 1_800_000_000_500_i64},
        "climate_state": {"is_climate_on": false, "climate_keeper_mode": "off"},
        "vehicle_state": {
            "locked": true, "is_user_present": false, "sentry_mode": false,
            "remote_start": false, "software_update": {"status": ""}
        }
    });
    // (body, phase, eligible with the default policy, eligible when an unlocked car
    // counts as in use)
    for (body, phase, eligible, eligible_when_locked_required) in [
        (driving, PollPhase::Driving, false, false),
        (parked_unlocked, PollPhase::Online, true, false),
        (charging, PollPhase::Charging, false, false),
    ] {
        let filtered = crate::owner_api::allowlisted_provider_response_v1(&json!({
            "response": body.clone()
        }))
        .expect("the allow-listed response");
        let through_filter = VehicleData::for_test(7, Value::Object(filtered));
        let direct = VehicleData::for_test(7, body);
        assert_eq!(poll_phase(&direct), phase);
        assert_eq!(poll_phase(&through_filter), phase);
        assert_eq!(sleep_eligible_with_policy(&direct, false), eligible);
        assert_eq!(sleep_eligible_with_policy(&through_filter, false), eligible);
        assert_eq!(
            sleep_eligible_with_policy(&direct, true),
            eligible_when_locked_required
        );
        assert_eq!(
            sleep_eligible_with_policy(&through_filter, true),
            eligible_when_locked_required
        );
    }
}

#[test]
fn a_fresh_online_list_recovers_an_install_that_went_stale() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    assert_eq!(core.scheduler.due_vehicles(core.t0), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Updating, false, core.t0);

    let stale_at = core.at(K_UPDATE_STALE.as_secs());
    assert!(core.scheduler.due_vehicles(stale_at).is_empty());
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Offline);

    let checked_at = stale_at + Duration::from_secs(30);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], checked_at);
    assert_eq!(core.scheduler.due_vehicles(checked_at), vec![id]);
}

// ---- FIX-SUSPEND-FALLBACK: a Suspended car whose stream is unusable -------------

/// Car 1 parked and idle to Suspended at t0+15 min (until t0+45 min), its stream
/// healthy when the suspension began.
fn suspended_with_stream(core: &mut Core) {
    let id = core_id(1);
    first_read_parked(core);
    core.scheduler.stream_healthy(id, core.t0);
    for minute in 1..=14 {
        let t = minutes(core, minute);
        clock_to(core, t);
        core.scheduler.due_vehicles(t);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
        core.scheduler.stream_healthy(id, t);
    }
    let t15 = minutes(core, 15);
    clock_to(core, t15);
    core.scheduler.due_vehicles(t15);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    assert_eq!(core.scheduler.vehicles[&id].reason, "suspended_idle");
}

#[test]
fn a_suspended_car_whose_stream_has_a_protocol_outage_is_polled_again() {
    let mut core = Core::owner();
    let id = core_id(1);
    suspended_with_stream(&mut core);
    // Last use was at t0, so the idle deadline is already past at fallback.
    core.scheduler.vehicles.get_mut(&id).unwrap().last_in_use = Some(core.t0);
    // At t0+20 min every stream attempt fails for a protocol fault.
    let t20 = minutes(&core, 20);
    clock_to(&core, t20);
    core.scheduler.stream_unusable(id);
    core.scheduler.stream_unhealthy(id, t20);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], t20);
    // The suspension ends at the next tick, long before t0+45 min, and the car is
    // read within one Online interval.
    assert_eq!(core.scheduler.due_vehicles(t20), vec![id]);
    {
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Online);
        assert_eq!(record.reason, "stream_unusable_polling");
        assert_eq!(record.suspended_until, None);
    }
    // Parked: it stays Online on the Online cadence (60 s), and the idle timer
    // does not suspend it again while the stream stays unusable.
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t20);
    assert_eq!(
        core.scheduler.vehicles[&id].phase,
        PollPhase::Online,
        "a parked reply must keep an unusable stream on the Online cadence"
    );
    assert_eq!(
        core.scheduler.vehicles[&id].next_read_due,
        Some(core.at(20 * 60 + 60))
    );
    assert!(core.scheduler.delay_until_next_action(t20) > Duration::ZERO);
    assert!(core.scheduler.due_vehicles(t20).is_empty());
    for minute in 21..=40 {
        let t = minutes(&core, minute);
        clock_to(&core, t);
        assert_eq!(core.scheduler.due_vehicles(t), vec![id], "t0+{minute} min");
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
        core.scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    // A drive that starts is seen at the next read.
    let t41 = minutes(&core, 41);
    clock_to(&core, t41);
    assert_eq!(core.scheduler.due_vehicles(t41), vec![id]);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Driving, false, t41);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Driving);
    // Once the stream is healthy again, the idle car is suspended as before.
    let mut parked = Core::owner();
    suspended_with_stream(&mut parked);
    let t20 = minutes(&parked, 20);
    clock_to(&parked, t20);
    parked.scheduler.stream_unusable(id);
    parked.scheduler.stream_unhealthy(id, t20);
    assert_eq!(parked.scheduler.due_vehicles(t20), vec![id]);
    parked
        .scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, t20);
    // The idle window restarted at that read (t0+20 min, ending t0+35 min); the
    // stream is healthy again from t0+21 min.
    for minute in 21..=34 {
        let t = minutes(&parked, minute);
        clock_to(&parked, t);
        parked.scheduler.stream_healthy(id, t);
        assert_eq!(
            parked.scheduler.due_vehicles(t),
            vec![id],
            "t0+{minute} min"
        );
        parked
            .scheduler
            .vehicle_succeeded(id, PollPhase::Online, true, t);
    }
    let t35 = minutes(&parked, 35);
    clock_to(&parked, t35);
    parked.scheduler.due_vehicles(t35);
    assert_eq!(parked.scheduler.vehicles[&id].phase, PollPhase::Suspended);
    assert_eq!(parked.scheduler.vehicles[&id].reason, "suspended_idle");
}

#[test]
fn a_suspended_car_with_a_healthy_or_merely_disconnected_stream_stays_suspended() {
    for network_loss in [false, true] {
        let mut core = Core::owner();
        let id = core_id(1);
        suspended_with_stream(&mut core);
        let t20 = minutes(&core, 20);
        clock_to(&core, t20);
        if network_loss {
            // A plain network loss is an outage, not an unusable stream.
            core.scheduler.stream_unhealthy(id, t20);
        } else {
            core.scheduler.stream_healthy(id, t20);
        }
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], t20);
        for t in [t20, minutes(&core, 30), minutes(&core, 44)] {
            clock_to(&core, t);
            assert!(
                core.scheduler.due_vehicles(t).is_empty(),
                "loss {network_loss}"
            );
            let record = &core.scheduler.vehicles[&id];
            assert_eq!(record.phase, PollPhase::Suspended);
            assert_ne!(record.reason, "stream_unusable_polling");
            assert_eq!(record.suspended_until, Some(minutes(&core, 45)));
        }
    }
}

#[test]
fn an_asleep_car_with_an_unusable_stream_is_not_woken() {
    let mut core = Core::owner();
    let id = core_id(1);
    suspended_with_stream(&mut core);
    // The car falls asleep during its suspension.
    let t20 = minutes(&core, 20);
    clock_to(&core, t20);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "asleep")], t20);
    assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Asleep);
    core.scheduler.stream_unusable(id);
    core.scheduler.stream_unhealthy(id, t20);
    for minute in [20, 21, 30, 60] {
        let t = minutes(&core, minute);
        clock_to(&core, t);
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "asleep")], t);
        assert!(core.scheduler.due_vehicles(t).is_empty(), "t0+{minute} min");
        let record = &core.scheduler.vehicles[&id];
        assert_eq!(record.phase, PollPhase::Asleep);
        assert_eq!(record.next_read_due, None);
        assert!(!record.wake_read_pending);
    }
}

#[test]
fn recorder_gap_repeated_transport_loss_checks_state_before_polling_a_suspended_car() {
    for answer in ["online", "asleep", "offline"] {
        let mut bed = StreamBed::new();
        bed.core = Core::owner();
        suspended_with_stream(&mut bed.core);
        let id = core_id(1);
        let t = minutes(&bed.core, 20);
        clock_to(&bed.core, t);
        bed.dispatch(StreamEvent::TransportUnavailable);
        assert!(bed.core.scheduler.due_vehicles(t).is_empty());
        assert!(bed.core.scheduler.due_offline_state_vehicles(t).is_empty());
        let retry = t + Duration::from_secs(2);
        clock_to(&bed.core, retry);
        bed.dispatch(StreamEvent::TransportUnavailable);
        // An old online report by itself cannot authorise a fresh data read.
        assert!(bed.core.scheduler.due_vehicles(retry).is_empty());
        assert_eq!(bed.core.scheduler.due_offline_state_vehicles(retry), [id]);
        bed.core
            .scheduler
            .accept_vehicle_state(id, answer.to_owned(), retry);
        let due = bed.core.scheduler.due_vehicles(retry);
        if answer == "online" {
            assert_eq!(due, [id]);
            assert_eq!(bed.core.scheduler.vehicles[&id].phase, PollPhase::Online);
            bed.core
                .scheduler
                .vehicle_succeeded(id, PollPhase::Online, true, retry);
            assert_eq!(bed.core.scheduler.vehicles[&id].phase, PollPhase::Online);
            assert_eq!(
                bed.core.scheduler.vehicles[&id].next_read_due,
                Some(retry + Duration::from_secs(60))
            );
            bed.dispatch(StreamEvent::Healthy);
            assert!(!bed.core.scheduler.vehicles[&id].stream.unusable);
        } else {
            assert!(due.is_empty(), "{answer} must not be polled");
        }
    }
}

#[test]
fn recorder_gap_transport_recovery_and_another_car_do_not_share_a_failure_streak() {
    let mut bed = StreamBed::new();
    bed.core = Core::owner();
    suspended_with_stream(&mut bed.core);
    let t = minutes(&bed.core, 20);
    clock_to(&bed.core, t);
    bed.dispatch(StreamEvent::TransportUnavailable);
    bed.dispatch(StreamEvent::Healthy);
    bed.dispatch(StreamEvent::TransportUnavailable);
    bed.core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online")],
        t,
    );
    assert!(!bed.core.scheduler.due_vehicles(t).contains(&core_id(1)));
    assert_eq!(
        bed.core.scheduler.vehicles[&core_id(1)].phase,
        PollPhase::Suspended
    );
    assert!(bed.core.scheduler.due_offline_state_vehicles(t).is_empty());
    bed.dispatch(StreamEvent::TransportUnavailable);
    bed.core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online")],
        t,
    );
    assert!(bed.core.scheduler.due_vehicles(t).contains(&core_id(1)));
    assert!(!bed.core.scheduler.vehicles[&core_id(2)].stream.unusable);
}

/// Car 1 Suspended, with the dispatcher of the stream in front of it.
fn suspended_bed() -> StreamBed {
    let mut bed = StreamBed::new();
    bed.core = Core::owner();
    suspended_with_stream(&mut bed.core);
    bed
}

/// A session accepts a replayed frame (`Healthy` only) and fails after `life`.
fn replay_then_drop(bed: &mut StreamBed, at: Instant, life: Duration) {
    clock_to(&bed.core, at);
    bed.dispatch(StreamEvent::Healthy);
    clock_to(&bed.core, at + life);
    bed.dispatch(StreamEvent::TransportUnavailable);
}

#[test]
fn recorder_gap_replay_only_recoveries_reach_the_transport_fallback() {
    let mut bed = suspended_bed();
    let id = core_id(1);
    let start = minutes(&bed.core, 20);
    let second = Duration::from_secs(1);
    replay_then_drop(&mut bed, start, second);
    assert!(bed.core.scheduler.due_vehicles(start + second).is_empty());
    assert!(bed.core.scheduler.due_offline_state_vehicles(start + second).is_empty());
    replay_then_drop(&mut bed, start + second * 2, second);
    let failed = start + second * 3;
    assert!(bed.core.scheduler.due_vehicles(failed).is_empty());
    assert_eq!(bed.core.scheduler.due_offline_state_vehicles(failed), [id]);

    // Another replay arrives before the state answer.
    let replay = start + second * 4;
    clock_to(&bed.core, replay);
    bed.dispatch(StreamEvent::Healthy);
    assert!(bed.core.scheduler.due_offline_state_vehicles(replay).is_empty());
    bed.core
        .scheduler
        .accept_vehicle_state(id, "online".to_owned(), replay);
    assert_eq!(bed.core.scheduler.due_vehicles(replay), [id]);
    assert_eq!(bed.core.scheduler.vehicles[&id].phase, PollPhase::Online);
    bed.core
        .scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, replay);
    clock_to(&bed.core, start + second * 5);
    bed.dispatch(StreamEvent::TransportUnavailable);
    assert!(bed.core.scheduler.vehicles[&id].stream.unusable);

    // A session that stays up ends the fallback, even with no fresh sample.
    let last = start + second * 6;
    clock_to(&bed.core, last);
    bed.dispatch(StreamEvent::Healthy);
    let almost = last + second * 59;
    clock_to(&bed.core, almost);
    bed.core.scheduler.due_vehicles(almost);
    assert!(bed.core.scheduler.vehicles[&id].stream.unusable);
    let stable = last + second * 60;
    clock_to(&bed.core, stable);
    bed.core.scheduler.due_vehicles(stable);
    assert!(!bed.core.scheduler.vehicles[&id].stream.unusable);
    assert_eq!(bed.core.scheduler.vehicles[&id].stream.transport_failures, 0);
}

#[test]
fn recorder_gap_stable_quiet_sessions_leave_a_suspended_car_alone() {
    let mut bed = suspended_bed();
    let id = core_id(1);
    let start = minutes(&bed.core, 20);
    for n in 0..3 {
        let at = start + Duration::from_secs(n * 62);
        replay_then_drop(&mut bed, at, Duration::from_secs(60));
        let end = at + Duration::from_secs(60);
        assert!(bed.core.scheduler.due_vehicles(end).is_empty());
        assert!(bed.core.scheduler.due_offline_state_vehicles(end).is_empty());
    }
    // One short recovery after them is still a one-off.
    let at = start + Duration::from_secs(186);
    replay_then_drop(&mut bed, at, Duration::from_secs(1));
    let end = at + Duration::from_secs(1);
    assert!(bed.core.scheduler.due_offline_state_vehicles(end).is_empty());
    assert_eq!(bed.core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
}

#[test]
fn recorder_gap_a_fresh_sample_ends_the_run_of_short_recoveries() {
    let mut bed = suspended_bed();
    let id = core_id(1);
    let start = minutes(&bed.core, 20);
    let second = Duration::from_secs(1);
    let parked = |bed: &StreamBed| {
        bed.telemetry(frame(StreamBed::now_ms(), Some("P"), None, Some(0)))
    };
    replay_then_drop(&mut bed, start, second);
    // The next session delivers a real sample before it fails.
    clock_to(&bed.core, start + second * 2);
    bed.dispatch(StreamEvent::Healthy);
    bed.dispatch(parked(&bed));
    bed.dispatch(StreamEvent::TransportUnavailable);
    replay_then_drop(&mut bed, start + second * 3, second);
    let once = start + second * 4;
    assert!(bed.core.scheduler.due_offline_state_vehicles(once).is_empty());

    // A sample after the fallback was asked for withdraws it.
    replay_then_drop(&mut bed, start + second * 5, second);
    let twice = start + second * 6;
    assert_eq!(bed.core.scheduler.due_offline_state_vehicles(twice), [id]);
    bed.dispatch(StreamEvent::Healthy);
    bed.dispatch(parked(&bed));
    bed.core
        .scheduler
        .accept_vehicle_state(id, "online".to_owned(), twice);
    assert!(bed.core.scheduler.due_vehicles(twice).is_empty());
    assert_eq!(bed.core.scheduler.vehicles[&id].phase, PollPhase::Suspended);
}

#[test]
fn recorder_gap_replay_only_recoveries_never_read_a_sleeping_car() {
    for answer in ["offline", "asleep"] {
        let mut bed = suspended_bed();
        let id = core_id(1);
        let start = minutes(&bed.core, 20);
        let second = Duration::from_secs(1);
        replay_then_drop(&mut bed, start, second);
        replay_then_drop(&mut bed, start + second * 2, second);
        let failed = start + second * 3;
        assert_eq!(bed.core.scheduler.due_offline_state_vehicles(failed), [id]);
        bed.core
            .scheduler
            .accept_vehicle_state(id, answer.to_owned(), failed);
        assert!(bed.core.scheduler.due_vehicles(failed).is_empty(), "{answer}");
        replay_then_drop(&mut bed, start + second * 70, second);
        let later = start + second * 71;
        assert!(bed.core.scheduler.due_vehicles(later).is_empty(), "{answer}");
        assert!(
            bed.core.scheduler.due_offline_state_vehicles(later).is_empty(),
            "{answer}"
        );
        assert_eq!(bed.core.scheduler.vehicles[&id].next_read_due, None);
    }
}

#[test]
fn recorder_gap_an_ended_session_never_becomes_stable_later() {
    for end in ["offline", "protocol", "auth", "run"] {
        let mut bed = suspended_bed();
        let id = core_id(1);
        let start = minutes(&bed.core, 20);
        let second = Duration::from_secs(1);
        replay_then_drop(&mut bed, start, second);
        replay_then_drop(&mut bed, start + second * 2, second);
        let failed = start + second * 3;
        assert_eq!(bed.core.scheduler.due_offline_state_vehicles(failed), [id]);
        let replay = start + second * 4;
        clock_to(&bed.core, replay);
        bed.dispatch(StreamEvent::Healthy);
        match end {
            "offline" => {
                bed.dispatch(StreamEvent::VehicleOffline);
            }
            "protocol" => {
                bed.dispatch(StreamEvent::ProtocolViolation);
            }
            "auth" => {
                bed.dispatch(StreamEvent::AuthRejected);
            }
            _ => bed.core.scheduler.stream_task_ended(id, replay),
        }
        // No connection for 70 seconds, then a failed attempt.
        let later = replay + second * 70;
        clock_to(&bed.core, later);
        bed.dispatch(StreamEvent::TransportUnavailable);
        let stream = &bed.core.scheduler.vehicles[&id].stream;
        assert_eq!(stream.short_recoveries, 2, "{end}");
        assert!(stream.transport_failures >= 2, "{end}");
        if matches!(end, "protocol" | "auth") {
            assert!(stream.unusable, "{end}");
        }
        bed.core
            .scheduler
            .accept_vehicle_state(id, "online".to_owned(), later);
        assert_eq!(bed.core.scheduler.due_vehicles(later), [id], "{end}");
    }
}

#[tokio::test]
async fn recorder_gap_a_run_stop_ends_the_unproven_session() {
    let mut bed = suspended_bed();
    let start = minutes(&bed.core, 20);
    let second = Duration::from_secs(1);
    replay_then_drop(&mut bed, start, second);
    replay_then_drop(&mut bed, start + second * 2, second);
    clock_to(&bed.core, start + second * 4);
    bed.dispatch(StreamEvent::Healthy);
    let mut streams = vec![bed.runtime];
    stop_all_streams_and_store(
        &bed.store,
        &mut bed.core.scheduler,
        &mut streams,
        &mut bed.cache,
        &mut StreamDrainResult::default(),
        &mut DrainBudget::new(Instant::now()),
    )
    .await
    .expect("stop");
    let stream = &bed.core.scheduler.vehicles[&core_id(1)].stream;
    assert_eq!(stream.unproven_since, None);
    assert_eq!(stream.short_recoveries, 2);
}

#[test]
fn recorder_gap_a_second_healthy_keeps_the_first_sessions_stable_minute() {
    let mut bed = suspended_bed();
    let id = core_id(1);
    let start = minutes(&bed.core, 20);
    let second = Duration::from_secs(1);
    replay_then_drop(&mut bed, start, second);
    replay_then_drop(&mut bed, start + second * 2, second);
    let first = start + second * 4;
    clock_to(&bed.core, first);
    bed.dispatch(StreamEvent::Healthy);
    // The stable session closes quietly; the next one opens before any tick.
    let next = first + second * 60;
    clock_to(&bed.core, next);
    bed.dispatch(StreamEvent::Healthy);
    assert!(!bed.core.scheduler.vehicles[&id].stream.unusable);
    clock_to(&bed.core, next + second);
    bed.dispatch(StreamEvent::TransportUnavailable);
    let stream = &bed.core.scheduler.vehicles[&id].stream;
    assert_eq!(stream.short_recoveries, 1);
    assert_eq!(stream.transport_failures, 1);
}

#[test]
fn recorder_gap_state_check_keeps_retry_after_and_ignores_a_late_answer() {
    let mut bed = StreamBed::new();
    bed.core = Core::owner();
    suspended_with_stream(&mut bed.core);
    let (one, two) = (core_id(1), core_id(2));
    let start = minutes(&bed.core, 20);
    clock_to(&bed.core, start);
    bed.core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "asleep")],
        start,
    );
    bed.core.scheduler.rate_limited(120, start);
    bed.dispatch(StreamEvent::TransportUnavailable);
    bed.dispatch(StreamEvent::TransportUnavailable);
    let early = start + Duration::from_secs(119);
    clock_to(&bed.core, early);
    assert!(bed.core.scheduler.due_offline_state_vehicles(early).is_empty());
    assert!(bed.core.scheduler.due_vehicles(early).is_empty());
    let check = start + Duration::from_secs(120);
    clock_to(&bed.core, check);
    assert!(bed.core.scheduler.due_vehicles(check).is_empty());
    assert_eq!(bed.core.scheduler.due_offline_state_vehicles(check), [one]);

    // The stream recovers while the check is in flight.
    bed.dispatch(StreamEvent::Healthy);
    bed.core
        .scheduler
        .accept_vehicle_state(one, "online".to_owned(), check);
    assert!(bed.core.scheduler.due_vehicles(check).is_empty());
    assert_eq!(bed.core.scheduler.vehicles[&one].phase, PollPhase::Suspended);

    // A later outage still gets its own check and resumes recording.
    let again = start + Duration::from_secs(200);
    clock_to(&bed.core, again);
    bed.dispatch(StreamEvent::TransportUnavailable);
    assert!(bed.core.scheduler.due_offline_state_vehicles(again).is_empty());
    bed.dispatch(StreamEvent::TransportUnavailable);
    assert_eq!(bed.core.scheduler.due_offline_state_vehicles(again), [one]);
    bed.core
        .scheduler
        .accept_vehicle_state(one, "online".to_owned(), again);
    assert_eq!(bed.core.scheduler.due_vehicles(again), [one]);
    // A list answer while that read is in flight cannot add another.
    bed.core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "asleep")],
        again,
    );
    assert!(bed.core.scheduler.due_vehicles(again).is_empty());
    bed.core
        .scheduler
        .vehicle_succeeded(one, PollPhase::Online, true, again);
    bed.core
        .scheduler
        .accept_vehicle_state(one, "online".to_owned(), again);
    assert!(bed.core.scheduler.due_vehicles(again).is_empty());
    assert_eq!(
        bed.core.scheduler.vehicles[&one].next_read_due,
        Some(again + Duration::from_secs(60))
    );
    assert_eq!(bed.core.scheduler.vehicles[&two].phase, PollPhase::Asleep);
    assert!(!bed.core.scheduler.vehicles[&two].stream.unusable);
}

#[test]
fn recorder_gap_continuous_stream_failure_finds_a_short_online_trip() {
    let mut bed = StreamBed::new();
    let id = core_id(1);
    bed.core.scheduler.continuous_recording = true;
    let t0 = bed.core.t0;
    // A parked read was just accepted. A complete 45 s journey can fit
    // between this and the next 60 s online poll if both reconnects fail.
    clock_to(&bed.core, t0 + Duration::from_secs(2));
    bed.dispatch(StreamEvent::TransportUnavailable);
    assert_eq!(
        bed.core.scheduler.vehicles[&id].next_read_due,
        Some(t0 + Duration::from_secs(60))
    );
    clock_to(&bed.core, t0 + Duration::from_secs(4));
    bed.dispatch(StreamEvent::TransportUnavailable);
    assert_eq!(bed.core.scheduler.list_interval(), Duration::from_secs(30));
    assert!(
        bed.core
            .scheduler
            .delay_until_next_action(t0 + Duration::from_secs(4))
            <= Duration::from_secs(6)
    );
    for sec in [10, 20, 30, 40] {
        let due = t0 + Duration::from_secs(sec);
        let early = due - Duration::from_millis(1);
        clock_to(&bed.core, early);
        assert!(bed.core.scheduler.due_vehicles(early).is_empty());
        clock_to(&bed.core, due);
        assert_eq!(bed.core.scheduler.due_vehicles(due), [id], "second {sec}");
        let phase = if sec == 10 {
            PollPhase::Online
        } else {
            PollPhase::Driving
        };
        bed.core.scheduler.vehicle_succeeded(id, phase, true, due);
    }
}

#[test]
fn recorder_gap_watch_respects_backoff_sleep_and_stream_recovery() {
    for stop in ["asleep", "offline", "backoff", "healthy", "windows"] {
        let mut bed = StreamBed::new();
        let id = core_id(1);
        bed.core.scheduler.continuous_recording = stop != "windows";
        let t0 = bed.core.t0;
        bed.dispatch(StreamEvent::TransportUnavailable);
        bed.dispatch(StreamEvent::TransportUnavailable);
        match stop {
            "asleep" | "offline" => {
                bed.core
                    .scheduler
                    .accept_discovery(vec![core_vehicle(1, stop)], t0);
            }
            "backoff" => {
                let record = bed.core.scheduler.vehicles.get_mut(&id).unwrap();
                record.consecutive_failures = 1;
                record.next_read_due = Some(t0 + Duration::from_secs(120));
            }
            "healthy" => {
                bed.dispatch(StreamEvent::Healthy);
            }
            _ => {}
        }
        let t = t0 + Duration::from_secs(45);
        clock_to(&bed.core, t);
        assert!(bed.core.scheduler.due_vehicles(t).is_empty(), "{stop}");
    }
}

#[test]
fn recorder_parked_transient_refreshes_state_before_retrying_a_silent_car() {
    for continuous in [true, false] {
        let mut core = Core::owner();
        core.scheduler.continuous_recording = continuous;
        first_read_parked(&mut core);
        let id = core_id(1);
        let failed = core.at(60);
        clock_to(&core, failed);
        assert_eq!(core.scheduler.due_vehicles(failed), vec![id]);
        core.scheduler
            .vehicle_class_failure(id, ErrorClass::Transient, Some(503), failed);
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Online);
        assert_eq!(
            core.scheduler.vehicles[&id].next_read_due,
            Some(core.at(120))
        );
        assert_eq!(core.scheduler.discovery_due(failed), continuous);
        if !continuous {
            continue;
        }
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "asleep")], failed);
        assert_eq!(core.scheduler.vehicles[&id].phase, PollPhase::Asleep);
        let later = core.at(300);
        clock_to(&core, later);
        assert!(core.scheduler.due_vehicles(later).is_empty());
        core.scheduler
            .accept_discovery(vec![core_vehicle(1, "online")], later);
        assert_eq!(core.scheduler.due_vehicles(later), vec![id]);
    }
}

#[test]
fn recorder_parked_transient_preserves_retry_and_does_not_delay_charging() {
    let mut core = Core::owner();
    core.scheduler.continuous_recording = true;
    let (one, two) = (core_id(1), core_id(2));
    let online = || vec![core_vehicle(1, "online"), core_vehicle(2, "online")];
    core.scheduler.accept_discovery(online(), core.t0);
    assert_eq!(core.scheduler.due_vehicles(core.t0).len(), 2);
    core.scheduler
        .vehicle_succeeded(one, PollPhase::Online, true, core.t0);
    core.scheduler
        .vehicle_succeeded(two, PollPhase::Charging, false, core.t0);
    let first = core.at(30);
    clock_to(&core, first);
    assert_eq!(core.scheduler.due_vehicles(first), vec![two]);
    core.scheduler
        .vehicle_succeeded(two, PollPhase::Charging, false, first);
    let retry = core.at(60);
    clock_to(&core, retry);
    assert_eq!(core.scheduler.due_vehicles(retry).len(), 2);
    core.scheduler
        .vehicle_class_failure(one, ErrorClass::Transient, Some(503), retry);
    core.scheduler
        .vehicle_succeeded(two, PollPhase::Charging, false, retry);
    assert!(core.scheduler.discovery_due(retry));
    core.scheduler.accept_discovery(online(), retry);
    assert_eq!(
        core.scheduler.vehicles[&one].next_read_due,
        Some(core.at(120))
    );
    let next = core.at(90);
    clock_to(&core, next);
    assert_eq!(core.scheduler.due_vehicles(next), vec![two]);
}

#[test]
fn recorder_parked_transient_shares_state_cadence_and_respects_list_floor() {
    let mut core = Core::owner();
    core.scheduler.continuous_recording = true;
    first_read_parked(&mut core);
    let recent = core.at(54);
    clock_to(&core, recent);
    core.scheduler
        .accept_discovery(vec![core_vehicle(1, "online")], recent);
    let failed = core.at(60);
    clock_to(&core, failed);
    let id = core_id(1);
    assert_eq!(core.scheduler.due_vehicles(failed), vec![id]);
    core.scheduler
        .vehicle_class_failure(id, ErrorClass::Transient, Some(503), failed);
    assert_eq!(core.scheduler.list_due_at(), Some(core.at(84)));
    core.scheduler.account.list_floor = Some(core.at(111));
    assert_eq!(core.scheduler.list_due_at(), Some(core.at(111)));
    assert_eq!(
        core.scheduler.vehicles[&id].next_read_due,
        Some(core.at(120))
    );
}

#[test]
fn a_store_failure_at_the_end_of_a_suspension_keeps_the_car_on_a_timer() {
    let mut core = Core::owner();
    let id = core_id(1);
    suspended_with_stream(&mut core);
    let ends = core.scheduler.vehicles[&id]
        .suspended_until
        .expect("the suspension's end");
    clock_to(&core, ends);
    core.scheduler.begin_tick();
    assert_eq!(core.scheduler.due_vehicles(ends), vec![id]);
    // A commit before the read's result (a reservation), then the result's own fails.
    let tick = core.scheduler.take_tick();
    core.scheduler.commit_succeeded(tick, ends);
    core.scheduler
        .vehicle_succeeded(id, PollPhase::Online, true, ends);
    let tick = core.scheduler.take_tick();
    core.scheduler.commit_failed(tick, ends);
    let retry = core.scheduler.account.wait.expect("the store wait").0;
    clock_to(&core, retry);
    assert_eq!(core.scheduler.due_vehicles(retry), vec![id]);
    assert!(
        !core.scheduler.requires_live_stream_power_gate(id),
        "still the read at the end of the suspension"
    );
    let error = CollectorError::OwnerApi(OwnerApiError::HttpStatus(503));
    core.scheduler.vehicle_failed_for_error(id, &error, retry);
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert!(record.next_read_due.is_some_and(|due| due > retry));
}

#[test]
fn a_suspended_car_left_without_a_timer_starts_a_new_suspension() {
    let mut core = Core::owner();
    let id = core_id(1);
    suspended_with_stream(&mut core);
    let now = minutes(&core, 20);
    clock_to(&core, now);
    {
        let record = core.scheduler.vehicles.get_mut(&id).unwrap();
        record.suspended_until = None;
        record.next_read_due = None;
    }
    assert!(core.scheduler.due_vehicles(now).is_empty(), "nothing is read for it");
    let record = &core.scheduler.vehicles[&id];
    assert_eq!(record.phase, PollPhase::Suspended);
    assert_eq!(record.suspended_until, Some(now + record.settings.suspend));
}

// The Owner dispatcher must leave work it does not select untouched.
fn owner_wake_with_two_online_cars() -> Core {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "asleep"), core_vehicle(2, "online"), core_vehicle(3, "online")],
        core.t0,
    );
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online"), core_vehicle(3, "online")],
        core.t0,
    );
    core
}


#[test]
fn owner_wake_withdrawn_by_sleep_or_offline_does_not_defer_due_reads() {
    for state in ["asleep", "offline"] {
        let mut core = owner_wake_with_two_online_cars();
        let one = core_id(1);
        core.scheduler.accept_discovery(
            vec![core_vehicle(1, state), core_vehicle(2, "online"), core_vehicle(3, "online")],
            core.t0,
        );
        let counts = core.scheduler.ledger.view().requests;
        let (checks, probes, reads) = core.scheduler.due_owner_batch(core.t0, &mut []);
        assert!(checks.is_empty() && probes.is_empty(), "{state}");
        assert_eq!(reads, [core_id(2), core_id(3)], "{state}");
        assert_eq!(core.scheduler.vehicles[&one].next_read_due, None, "{state}");
        assert!(!core.scheduler.vehicles[&one].in_flight, "{state}");
        assert!(!core.scheduler.vehicles[&one].wake_read_pending, "{state}");
        assert_eq!(core.scheduler.ledger.view().requests, counts, "{state}");
    }
}

#[test]
fn owner_wake_expired_by_timer_falls_back_to_due_reads() {
    let mut core = owner_wake_with_two_online_cars();
    let car = core.scheduler.vehicles.get_mut(&core_id(1)).unwrap();
    car.phase = PollPhase::Online;
    car.suspend_at = Some(core.t0);
    let (checks, probes, reads) = core.scheduler.due_owner_batch(core.t0, &mut []);
    assert!(checks.is_empty() && probes.is_empty());
    assert_eq!(reads, [core_id(2), core_id(3)]);
    assert_eq!(core.scheduler.vehicles[&core_id(1)].phase, PollPhase::Suspended);
    assert!(!core.scheduler.vehicles[&core_id(1)].in_flight);
}

#[test]
fn owner_wake_failure_and_account_stops_preserve_the_deferred_read() {
    for credential_stop in [false, true] {
        let mut core = owner_wake_with_two_online_cars();
        let (one, two) = (core_id(1), core_id(2));
        let due_two = core.scheduler.vehicles[&two].next_read_due;
        let counts = core.scheduler.ledger.view().requests;
        assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).2, [one]);
        if credential_stop {
            core.scheduler.vehicle_failed_for_error(
                one, &CollectorError::OwnerApiAuth(OwnerApiAuthError::NotSignedIn), core.t0,
            );
        } else {
            core.scheduler.vehicle_failed_for_error(one, &ep_rate_limited(120), core.t0);
        }
        assert!(!core.scheduler.vehicles[&one].in_flight);
        assert_eq!(core.scheduler.vehicles[&two].next_read_due, due_two);
        assert!(!core.scheduler.vehicles[&two].in_flight);
        assert!(core.scheduler.due_owner_batch(core.t0, &mut []).2.is_empty());
        assert_eq!(core.scheduler.vehicles[&two].next_read_due, due_two);
        assert_eq!(core.scheduler.ledger.view().requests, counts);
        let resume = core.at(120);
        clock_to(&core, resume);
        if credential_stop {
            core.scheduler.clear_credential_stop(resume);
        }
        let (_, _, reads) = core.scheduler.due_owner_batch(resume, &mut []);
        assert!(reads.contains(&two), "deferred car after stop: {credential_stop}");
        assert_eq!(core.scheduler.ledger.view().requests, counts);
    }
}

#[test]
fn owner_wake_defers_a_due_service_probe_without_consuming_its_timer() {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "asleep"), core_vehicle(2, "online"), core_vehicle(3, "online")],
        core.t0,
    );
    assert!(core.scheduler.enter_service_mode(core_id(3), core.t0));
    let probe_due = core.scheduler.vehicles[&core_id(3)].next_probe_due.unwrap();
    clock_to(&core, probe_due);
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online"), core_vehicle(3, "online")],
        probe_due,
    );
    let counts = core.scheduler.ledger.view().requests;
    let (checks, probes, reads) = core.scheduler.due_owner_batch(probe_due, &mut []);
    assert!(checks.is_empty() && probes.is_empty());
    assert_eq!(reads, [core_id(1)]);
    assert_eq!(core.scheduler.vehicles[&core_id(3)].next_probe_due, Some(probe_due));
    assert!(!core.scheduler.vehicles[&core_id(3)].in_flight);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
    core.scheduler.vehicle_succeeded(core_id(1), PollPhase::Online, true, probe_due);
    let (_, probes, reads) = core.scheduler.due_owner_batch(probe_due, &mut []);
    assert_eq!(probes, [(core_id(3), ProbeKind::ServiceRecord)]);
    assert!(reads.contains(&core_id(2)));
    assert!(core.scheduler.vehicles[&core_id(3)].in_flight);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
}

#[test]
fn owner_wakes_share_fair_turns_with_checks_probes_and_reads() {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "asleep"), core_vehicle(2, "asleep"),
            core_vehicle(3, "online"), core_vehicle(4, "online"), core_vehicle(5, "online")],
        core.t0,
    );
    assert!(core.scheduler.enter_service_mode(core_id(5), core.t0));
    let now = core.scheduler.vehicles[&core_id(5)].next_probe_due.unwrap();
    clock_to(&core, now);
    core.scheduler.accept_discovery((1..=5).map(|id| core_vehicle(id, "online")).collect(), now);
    core.scheduler.schedule_offline_state_fetch(core_id(4), now);
    let counts = core.scheduler.ledger.view().requests;
    assert_eq!(core.scheduler.due_owner_batch(now, &mut []).2, [core_id(1)]);
    assert_eq!(core.scheduler.vehicles[&core_id(5)].next_probe_due, Some(now));
    assert_eq!(core.scheduler.vehicles[&core_id(4)].next_check_due, Some(now));
    core.scheduler.vehicle_succeeded(core_id(1), PollPhase::Online, true, now);
    let (checks, probes, reads) = core.scheduler.due_owner_batch(now, &mut []);
    assert_eq!(checks, [core_id(4)]);
    assert_eq!(probes, [(core_id(5), ProbeKind::ServiceRecord)]);
    assert_eq!(reads, [core_id(3), core_id(4)]);
    assert!(!core.scheduler.vehicles[&core_id(2)].in_flight);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
    assert!(core.scheduler.due_owner_batch(now, &mut []).2.is_empty());
    core.scheduler.accept_vehicle_state(core_id(4), "online".to_owned(), now);
    core.scheduler.probe_finished(core_id(5), ProbeOutcome::InService(true), now);
    for id in [core_id(3), core_id(4)] {
        core.scheduler.vehicle_succeeded(id, PollPhase::Online, true, now);
    }
    let (checks, probes, reads) = core.scheduler.due_owner_batch(now, &mut []);
    assert!(checks.is_empty() && probes.is_empty());
    assert_eq!(reads, [core_id(2)]);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
}

#[test]
fn owner_wake_then_normal_batch_obeys_due_times_and_capacity() {
    let mut core = Core::owner();
    let initial = vec![core_vehicle(1, "asleep"), core_vehicle(2, "online"),
        core_vehicle(3, "online"), core_vehicle(4, "online"), core_vehicle(5, "online"),
        core_vehicle(6, "online")];
    core.scheduler.accept_discovery(initial, core.t0);
    // Car 6 has just been read, so its next timer is in the future.
    let first = core.scheduler.due_vehicles(core.t0);
    assert_eq!(first.len(), K_MAX_IN_FLIGHT);
    for id in first {
        core.scheduler.vehicle_succeeded(id, PollPhase::Online, true, core.t0);
    }
    assert_eq!(core.scheduler.due_vehicles(core.t0), [core_id(6)]);
    core.scheduler.vehicle_succeeded(core_id(6), PollPhase::Online, true, core.t0);
    let wake_at = core.at(60);
    clock_to(&core, wake_at);
    core.scheduler.accept_discovery(
        (1..=6).map(|id| core_vehicle(id, "online")).collect(), wake_at,
    );
    let counts = core.scheduler.ledger.view().requests;
    assert_eq!(core.scheduler.due_owner_batch(wake_at, &mut []).2, [core_id(1)]);
    core.scheduler.vehicle_succeeded(core_id(1), PollPhase::Online, true, wake_at);
    let (_, _, batch) = core.scheduler.due_owner_batch(wake_at, &mut []);
    assert_eq!(batch, [core_id(2), core_id(3), core_id(4), core_id(5)]);
    let remaining = core.scheduler.vehicles[&core_id(6)].next_read_due;
    assert!(remaining.is_some_and(|due| due <= wake_at));
    assert!(!core.scheduler.vehicles[&core_id(6)].in_flight);
    assert!(core.scheduler.due_owner_batch(wake_at, &mut []).2.is_empty());
    core.scheduler.vehicle_succeeded(core_id(2), PollPhase::Online, true, wake_at);
    assert_eq!(core.scheduler.due_owner_batch(wake_at, &mut []).2, [core_id(6)]);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
}

#[test]
fn owner_wake_does_not_pull_a_future_read_forward() {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "asleep"), core_vehicle(2, "online")], core.t0,
    );
    assert_eq!(core.scheduler.due_vehicles(core.t0), [core_id(2)]);
    core.scheduler.vehicle_succeeded(core_id(2), PollPhase::Online, true, core.t0);
    let next = core.scheduler.vehicles[&core_id(2)].next_read_due.unwrap();
    let wake_at = next - Duration::from_secs(1);
    clock_to(&core, wake_at);
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online")], wake_at,
    );
    let rows = core.scheduler.ledger.rows();
    assert_eq!(core.scheduler.due_owner_batch(wake_at, &mut []).2, [core_id(1)]);
    assert_eq!(core.scheduler.vehicles[&core_id(2)].next_read_due, Some(next));
    core.scheduler.vehicle_succeeded(core_id(1), PollPhase::Online, true, wake_at);
    assert!(core.scheduler.due_owner_batch(wake_at, &mut []).2.is_empty());
    assert!(!core.scheduler.vehicles[&core_id(2)].in_flight);
    assert_eq!(core.scheduler.ledger.rows(), rows);
    clock_to(&core, next);
    assert_eq!(core.scheduler.due_owner_batch(next, &mut []).2, [core_id(2)]);
    assert_eq!(core.scheduler.ledger.rows(), rows);
}

#[test]
fn owner_wake_defers_an_unrelated_check_until_the_read_finishes() {
    let mut core = owner_wake_with_two_online_cars();
    let (wake, checked) = (core_id(1), core_id(3));
    core.scheduler.schedule_offline_state_fetch(checked, core.t0);
    let due = core.scheduler.vehicles[&checked].next_check_due;
    let counts = core.scheduler.ledger.view().requests;
    assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).2, [wake]);
    let (checks, probes, reads) = core.scheduler.due_owner_batch(core.t0, &mut []);
    assert!(checks.is_empty() && probes.is_empty() && reads.is_empty());
    assert_eq!(core.scheduler.vehicles[&checked].next_check_due, due);
    assert_eq!(core.scheduler.ledger.view().requests, counts);
    core.scheduler.vehicle_succeeded(wake, PollPhase::Online, true, core.t0);
    assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).0, [checked]);
}

#[test]
fn owner_wake_with_own_targeted_check_keeps_ordinary_collision_order() {
    for future in [false, true] {
        let mut core = owner_wake_with_two_online_cars();
        let wake = core_id(1);
        let due = if future { core.at(20) } else { core.t0 };
        core.scheduler.schedule_offline_state_fetch(wake, due);
        let (checks, _, reads) = core.scheduler.due_owner_batch(core.t0, &mut []);
        assert_eq!(checks.contains(&wake), !future);
        assert_eq!(reads, [wake, core_id(2), core_id(3)]);
        assert_eq!(core.scheduler.vehicles[&wake].next_check_due, Some(due));
        assert!(!core.scheduler.owner_normal_batch_next);
    }
}

#[test]
fn owner_wakes_with_a_pending_408_keep_collision_order() {
    for future_check in [false, true] {
        let mut core = Core::owner();
        core.scheduler.accept_discovery(
            vec![core_vehicle(1, "asleep"), core_vehicle(2, "online")], core.t0,
        );
        assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).2, [core_id(2)]);
        core.scheduler.vehicle_failed_for_error(
            core_id(2), &CollectorError::OwnerApi(OwnerApiError::HttpStatus(408)), core.t0,
        );
        let asleep = core.at(1);
        clock_to(&core, asleep);
        core.scheduler.accept_discovery(
            vec![core_vehicle(1, "asleep"), core_vehicle(2, "asleep")], asleep,
        );
        assert_eq!(core.scheduler.due_owner_batch(asleep, &mut []).0, [core_id(2)]);
        core.scheduler.offline_state_failed_for_error(
            core_id(2), &CollectorError::OwnerApi(OwnerApiError::HttpStatus(503)), asleep,
        );
        let check_due = core.scheduler.vehicles[&core_id(2)].next_check_due.unwrap();
        let wake = if future_check { core.at(2) } else { check_due };
        assert_eq!(check_due > wake, future_check);
        clock_to(&core, wake);
        core.scheduler.accept_discovery(
            vec![core_vehicle(1, "online"), core_vehicle(2, "online")], wake,
        );
        let (checks, probes, reads) = core.scheduler.due_owner_batch(wake, &mut []);
        assert!(checks.is_empty() && probes.is_empty());
        assert_eq!(reads, [core_id(1)]);
        assert_eq!(core.scheduler.vehicles[&core_id(2)].next_check_due, Some(check_due));
        core.scheduler.vehicle_succeeded(core_id(1), PollPhase::Online, true, wake);
        let (checks, probes, reads) = core.scheduler.due_owner_batch(wake, &mut []);
        assert_eq!(checks.contains(&core_id(2)), !future_check);
        assert!(probes.is_empty());
        assert_eq!(reads, [core_id(2)]);
        assert_eq!(core.scheduler.vehicles[&core_id(2)].next_check_due, Some(check_due));
        if !future_check {
            core.scheduler.accept_vehicle_state(core_id(2), "asleep".to_owned(), wake);
            core.scheduler.release_in_flight();
            assert!(core.scheduler.due_owner_batch(wake, &mut []).2.is_empty());
            assert!(core.scheduler.vehicles[&core_id(2)].next_check_due.is_none());
        }
    }
}

#[test]
fn owner_wake_without_deferred_work_leaves_no_priority_debt() {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(vec![core_vehicle(1, "asleep")], core.t0);
    core.scheduler.accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).2, [core_id(1)]);
    assert!(!core.scheduler.owner_normal_batch_next);
}

#[test]
fn owner_wake_selection_orders_deadlines_before_ids() {
    let mut core = Core::owner();
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "asleep"), core_vehicle(2, "asleep")], core.t0,
    );
    core.scheduler.accept_discovery(
        vec![core_vehicle(1, "online"), core_vehicle(2, "online")], core.t0,
    );
    let later = core.at(1);
    core.scheduler.vehicles.get_mut(&core_id(1)).unwrap().next_read_due = Some(later);
    assert_eq!(core.scheduler.due_owner_batch(later, &mut []).2, [core_id(2)]);
}

#[test]
fn owner_wake_after_408_keeps_the_due_state_check() {
    let mut core = Core::owner();
    let id = core_id(1);
    core.scheduler.accept_discovery(vec![core_vehicle(1, "online")], core.t0);
    assert_eq!(core.scheduler.due_owner_batch(core.t0, &mut []).2, [id]);
    core.scheduler.vehicle_failed_for_error(
        id, &CollectorError::OwnerApi(OwnerApiError::HttpStatus(408)), core.t0,
    );
    let check = core.at(1);
    clock_to(&core, check);
    core.scheduler.accept_discovery(vec![core_vehicle(1, "asleep")], check);
    assert_eq!(core.scheduler.due_owner_batch(check, &mut []).0, [id]);
    core.scheduler.offline_state_failed_for_error(
        id, &CollectorError::OwnerApi(OwnerApiError::HttpStatus(503)), check,
    );
    let retry = core.scheduler.vehicles[&id].next_check_due.unwrap();
    clock_to(&core, retry);
    core.scheduler.accept_discovery(vec![core_vehicle(1, "online")], retry);
    let (checks, _, reads) = core.scheduler.due_owner_batch(retry, &mut []);
    assert_eq!(checks, [id]);
    assert_eq!(reads, [id]);
    assert_eq!(core.scheduler.vehicles[&id].next_check_due, Some(retry));
    core.scheduler.accept_vehicle_state(id, "online".to_owned(), retry);
    assert!(core.scheduler.vehicles[&id].next_check_due.is_none());
}
