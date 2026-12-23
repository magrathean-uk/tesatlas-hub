// SPDX-License-Identifier: AGPL-3.0-only

// The full and the delta writer hold one row to one set of rules, so a base
// folded from served deltas can always be written again.

/// The rows of `source` as one delta, under the shared fixture binding.
fn delta_of(source: &ProjectionSnapshot) -> ProjectionDelta {
    ProjectionDelta {
        binding: binding(),
        sequence: SequenceRange {
            from_exclusive: 7,
            to_inclusive: 8,
        },
        parent_digest: Sha256Digest::of_bytes(b"base-lineage"),
        cars: Vec::new(),
        car_settings: Vec::new(),
        drives: source.drives.clone(),
        positions: source.positions.clone(),
        charges: source.charges.clone(),
        charge_samples: source.charge_samples.clone(),
        states: Vec::new(),
        updates: Vec::new(),
        tombstones: Vec::new(),
    }
}

/// Whether the full and the delta writer take the rows of `source`.
fn both_writers(source: &ProjectionSnapshot) -> (bool, bool) {
    let temporary = crate::private_tempdir().unwrap();
    let writer = ProjectionPackWriter::new(temporary.path().join("packs"));
    let accepted = |result: Result<BuiltProjectionPack, ProjectionPackError>| match result {
        Ok(_) => true,
        Err(ProjectionPackError::Invalid(_)) => false,
        Err(other) => panic!("unexpected refusal: {other}"),
    };
    (
        accepted(writer.write_full_snapshot_with_states_and_updates(&request(source), &[], &[])),
        accepted(writer.write_delta(&delta_request(&delta_of(source)))),
    )
}

#[test]
fn the_full_writer_takes_every_reading_a_served_delta_may_hold() {
    let mut source = snapshot();
    source.drives[0].efficiency = Some(-1.0);
    source.drives[0].start_rated_range_km = Some(-1.0);
    source.positions[0].rated_battery_range_km = Some(-1.0);
    source.charges[0].charge_energy_used_kwh = Some(-1.0);
    source.charges[0].end_rated_range_km = Some(-1.0);
    let sample = &mut source.charge_samples[0];
    sample.charger_power_kw = Some(-1.0);
    sample.charger_voltage = Some(-1.0);
    sample.charger_actual_current = Some(-1.0);
    sample.charger_pilot_current = Some(-1.0);
    sample.ideal_range_km = Some(-1.0);
    sample.rated_range_km = Some(-1.0);
    assert_eq!(both_writers(&source), (true, true));
}

#[test]
fn both_writers_refuse_the_same_unusable_rows() {
    type Spoil = fn(&mut ProjectionSnapshot);
    let cases: [(&str, Spoil); 7] = [
        ("position at 0, 0", |source| {
            source.positions[0].latitude = 0.0;
            source.positions[0].longitude = 0.0;
        }),
        ("negative odometer", |source| source.positions[0].odometer = Some(-1.0)),
        ("state of charge", |source| source.positions[0].battery_level = Some(101)),
        ("usable state of charge", |source| {
            source.charge_samples[0].usable_battery_level = Some(-1);
        }),
        ("negative energy", |source| {
            source.charge_samples[0].charge_energy_added_kwh = Some(-1.0);
        }),
        ("negative distance", |source| source.drives[0].distance_km = Some(-1.0)),
        ("endless current", |source| {
            source.charge_samples[0].charger_actual_current = Some(f64::INFINITY);
        }),
    ];
    for (name, spoil) in cases {
        let mut source = snapshot();
        spoil(&mut source);
        assert_eq!(both_writers(&source), (false, false), "{name}");
    }
}
