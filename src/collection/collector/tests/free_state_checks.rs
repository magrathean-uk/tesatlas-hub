// SPDX-License-Identifier: AGPL-3.0-only

// Tesla's vehicle-list endpoint is not charged (page read on 2026-12-25): what
// the published pricing costs, and what happens to a month that the ledger
// already holds with state checks counted at the old price.

/// A Fleet scheduler at the published pricing, stopped by the cap, that loads
/// the month's stored rows as a restarted Hub does.
fn restarted_at_the_cap(data: i64, state: i64) -> (VehicleScheduler, Instant) {
    let t0 = Instant::now();
    let clock = ManualClock::new(t0, utc_ms(2026, 12, 25, 0));
    let mut scheduler = VehicleScheduler::new_with(
        core_cadence(),
        crate::config::CollectorMode::FleetPolling,
        k7_policy(1_000, crate::config::FLEET_PRICING),
        t0,
        clock,
        FixedJitter::constant(0.0),
    );
    scheduler.account.state = AccountState::CapReached;
    scheduler.load_counters(
        &[
            counter_row("2026-12", "fleet_polling", "data", data, data, data),
            counter_row("2026-12", "fleet_polling", "state", state, state, state),
        ],
        t0,
    );
    (scheduler, t0)
}

#[test]
fn a_list_of_the_cars_has_no_price_at_the_published_rates() {
    assert_eq!(
        price_units(&crate::config::FLEET_PRICING, RequestCategory::State),
        None
    );
}

#[test]
fn an_ordinary_month_at_the_published_rates_costs_1340_cents_and_stops_on_day_24() {
    let policy = k7_policy(1_000, crate::config::FLEET_PRICING);
    let example = consent_example(&policy, 31, 1_000);
    assert_eq!(example.reads_per_day, 216);
    // One list per 30 s, none of them charged.
    assert_eq!(example.lists_per_day, 2_880);
    assert_eq!(example.daily_units, 64_800);
    assert_eq!(example.monthly_gross_cents, 1_340);
    assert_eq!(example.stop_day, Some(24));
    // A cap of that amount covers the month.
    assert_eq!(consent_example(&policy, 31, 1_340).stop_day, Some(32));
}

#[test]
fn state_checks_counted_earlier_in_the_month_no_longer_cost_anything() {
    let (scheduler, t0) = restarted_at_the_cap(100, 4_900);
    let view = scheduler.status(t0);
    // The counts stay; only the data reads are priced: 100 x 0.2 cents.
    assert_eq!(view.requests[RequestCategory::State.index()].1, 4_900);
    assert_eq!(view.estimate.expect("estimate").gross_cents, 20);
}

#[test]
fn a_stop_that_state_checks_caused_is_lifted_when_one_data_read_fits() {
    // 4,999 reads are 1,499,700 U: exactly one more fits under 1,500,000 U.
    let (mut scheduler, t0) = restarted_at_the_cap(4_999, 5_000);
    assert_eq!(scheduler.account.state, AccountState::Collecting);
    scheduler.plan_reservation(&[(RequestCategory::Data, 1)], t0);
    let rows = scheduler.ledger.rows();
    scheduler.ledger.mark_persisted(&rows);
    assert_eq!(
        scheduler.admit_request(RequestCategory::Data, t0),
        Admission::Admitted
    );
    assert_eq!(
        scheduler.admit_request(RequestCategory::Data, t0),
        Admission::Withheld(Withheld::Cap)
    );
}

#[test]
fn a_stop_that_the_data_reads_alone_caused_stays() {
    let (scheduler, t0) = restarted_at_the_cap(5_000, 5_000);
    assert_eq!(scheduler.account.state, AccountState::CapReached);
    assert_eq!(
        scheduler.status(t0).estimate.expect("estimate").gross_cents,
        1_000
    );
}

#[tokio::test]
async fn at_the_published_rates_a_sleeping_car_is_listed_every_30_s_and_costs_nothing() {
    // A cap of zero stops every billed request, so each list here is a free one.
    let mut bed = FleetBed::new(k7_policy(0, crate::config::FLEET_PRICING), "asleep").await;
    bed.tick().await;
    for _ in 0..3 {
        bed.advance(Duration::from_secs(30));
        bed.tick().await;
    }
    assert_eq!((bed.lists(), bed.reads()), (4, 0));
    assert_eq!(bed.scheduler.account.state, AccountState::Collecting);
    let state = bed.row("state").expect("state row");
    assert_eq!((state.sent, state.billable, state.reserved), (4, 0, 0));
    let status = bed.scheduler.status(bed.clock.mono_now());
    assert_eq!(status.estimate.expect("estimate").gross_cents, 0);
    assert!(bed.violations().is_empty(), "{:?}", bed.violations());
}

#[tokio::test]
async fn at_the_published_rates_a_402_holds_the_lists_for_six_hours_and_then_one_goes_out() {
    let mut bed = FleetBed::new(k7_policy(1_000, crate::config::FLEET_PRICING), "asleep").await;
    bed.tick().await;
    bed.fake.list_status.store(402, Ordering::SeqCst);
    bed.advance(Duration::from_secs(30));
    bed.tick().await;
    assert_eq!(bed.lists(), 2);
    assert_eq!(bed.scheduler.account.state, AccountState::BillingSuspended);
    // Every state check time up to the last one before the probe: 719 x 30 s.
    for check in 1..720 {
        bed.advance(Duration::from_secs(30));
        bed.tick().await;
        assert_eq!(bed.lists(), 2, "state check {check} after the 402");
    }
    // Six hours after the 402 one list goes out, and Tesla still says 402.
    for _ in 0..5 {
        bed.advance(Duration::from_secs(30));
        bed.tick().await;
        assert_eq!(bed.lists(), 3);
    }
    assert_eq!(bed.scheduler.account.state, AccountState::BillingSuspended);
    let state = bed.row("state").expect("state row");
    assert_eq!((state.sent, state.billable, state.reserved), (3, 0, 0));
    assert!(bed.violations().is_empty(), "{:?}", bed.violations());
}

/// A list takes no reservation, so nothing but the store wait holds it back while
/// commits fail. The unstored counts make each tick of that wait try a commit, and
/// each failure moves the end of the wait further on.
#[tokio::test]
async fn at_the_published_rates_failing_commits_stop_the_lists_until_the_store_is_back() {
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    let witness = seam.clone();
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam, async move {
            let mut bed =
                FleetBed::new(k7_policy(1_000, crate::config::FLEET_PRICING), "asleep").await;
            bed.tick().await;
            assert_eq!(bed.lists(), 1);
            witness.set_tick_commit_fault(true);
            let attempts = witness.tick_commit_attempts.load(Ordering::SeqCst);
            // Half an hour of ticks, 5 s apart as the loop's longest wait is.
            let mut sent_at = Vec::new();
            for seconds in (5..=1_800).step_by(5) {
                let before = bed.lists();
                bed.advance(Duration::from_secs(5));
                bed.tick().await;
                if bed.lists() > before {
                    sent_at.push(seconds);
                }
            }
            // The state check that was due, one retry 5 s later, and no more.
            assert_eq!(sent_at, vec![30, 35]);
            assert!(
                witness.tick_commit_attempts.load(Ordering::SeqCst) > attempts + 2,
                "the ticks of the wait try to store the counts"
            );
            // The store is back: one tick stores the counts and ends the wait, and
            // the next one lists.
            witness.set_tick_commit_fault(false);
            bed.advance(Duration::from_secs(5));
            bed.tick().await;
            assert_eq!(bed.lists(), 3);
            bed.advance(Duration::from_secs(5));
            bed.tick().await;
            assert_eq!((bed.lists(), bed.reads()), (4, 0));
            let state = bed.row("state").expect("state row");
            assert_eq!((state.sent, state.billable, state.reserved), (4, 0, 0));
            assert!(bed.violations().is_empty(), "{:?}", bed.violations());
        })
        .await;
}
