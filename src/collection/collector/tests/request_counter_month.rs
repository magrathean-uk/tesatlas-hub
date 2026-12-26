// SPDX-License-Identifier: AGPL-3.0-only

// The Fleet month when the host's clock jumps or the host sleeps (C3 R25, R26).
// `clock.step_wall_ms` moves the wall clock alone, as a wrong clock, a correction
// or a paused virtual machine does; `clock.suspend` is real sleep;
// `clock.advance` is running time. Synthetic data only.

const HOUR: Duration = Duration::from_secs(60 * 60);

/// Refresh twice, as two checks in a row do, and read the month.
fn month_after_checks(bed: &LedgerBed) -> String {
    bed.ledger.refresh_month();
    bed.ledger.refresh_month();
    bed.ledger.view().month
}

/// Running time, checked every hour as the loop does.
fn run_for(bed: &LedgerBed, hours: u32) {
    for _ in 0..hours {
        bed.clock.advance(HOUR);
        bed.ledger.refresh_month();
    }
}

fn october_31_23h() -> LedgerBed {
    LedgerBed::fleet(1_000, utc_ms(2026, 10, 31, 23))
}

#[test]
fn month_clock_a_jump_over_november_does_not_open_december_after_november() {
    let bed = october_31_23h();
    // The wall clock says 1 December; no time has passed.
    bed.clock.step_wall_ms(utc_ms(2026, 12, 1, 0) - utc_ms(2026, 10, 31, 23));
    assert_eq!(month_after_checks(&bed), "2026-10");
    run_for(&bed, 1);
    assert_eq!(month_after_checks(&bed), "2026-11");
    // November lasts its whole length of running time.
    run_for(&bed, 30 * 24 - 1);
    assert_eq!(month_after_checks(&bed), "2026-11");
}

#[test]
fn month_clock_a_jump_to_late_november_does_not_open_december_two_days_later() {
    let bed = october_31_23h();
    bed.clock.step_wall_ms(utc_ms(2026, 11, 29, 0) - utc_ms(2026, 10, 31, 23));
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2026-11");
    run_for(&bed, 3 * 24);
    assert_eq!(bed.ledger.view().month, "2026-11");
}

#[test]
fn month_clock_a_stop_by_the_cap_stays_after_a_jump() {
    // One cent: five data reads.
    let bed = LedgerBed::fleet(1, utc_ms(2026, 10, 31, 23));
    bed.clock.step_wall_ms(utc_ms(2026, 12, 1, 0) - utc_ms(2026, 10, 31, 23));
    run_for(&bed, 1);
    bed.reserve(&[(RequestCategory::Data, 5)]);
    for _ in 0..5 {
        assert_eq!(bed.ledger.start(RequestCategory::Data), Admission::Admitted);
        bed.ledger.complete(RequestCategory::Data, true);
    }
    run_for(&bed, 1);
    assert_eq!(
        bed.ledger.start(RequestCategory::Data),
        Admission::Withheld(Withheld::Cap)
    );
}

/// A guard: it also passes on the earlier rule, which froze the anchor at a jump.
#[test]
fn month_clock_guard_a_corrected_jump_leaves_no_trace() {
    let bed = october_31_23h();
    let jump = utc_ms(2026, 12, 1, 0) - utc_ms(2026, 10, 31, 23);
    bed.clock.step_wall_ms(jump);
    run_for(&bed, 1);
    // NTP brings the wall clock back to 1 November 00:00.
    bed.clock.step_wall_ms(-jump);
    assert_eq!(month_after_checks(&bed), "2026-11");
    run_for(&bed, 30 * 24 - 1);
    assert_eq!(bed.ledger.view().month, "2026-11");
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2026-12");
}

#[test]
fn month_clock_a_step_back_and_its_correction_do_not_delay_the_next_month() {
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 11, 30, 22));
    bed.clock.step_wall_ms(-40 * K7_DAY_MS);
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2026-11");
    bed.clock.step_wall_ms(40 * K7_DAY_MS);
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2026-12");
}

#[test]
fn month_clock_a_head_start_ends_with_the_month() {
    // The Hub starts 23 days ahead, on 28 November, and is corrected to 5 November.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 11, 28, 0));
    bed.clock.step_wall_ms(-23 * K7_DAY_MS);
    // To 15 December: December began on its first day.
    run_for(&bed, 40 * 24);
    assert_eq!(bed.ledger.view().month, "2026-12");
    // A wrong date, 20 days ahead, is in January.
    bed.clock.step_wall_ms(20 * K7_DAY_MS);
    assert_eq!(month_after_checks(&bed), "2026-12");
}

#[test]
fn month_clock_a_clock_behind_at_the_start_counts_from_the_stored_month() {
    // The host starts on 20 October; the store already counted in November.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 10, 20, 0));
    bed.ledger
        .load(&[counter_row("2026-11", "fleet_polling", "data", 1, 1, 1)]);
    bed.clock.step_wall_ms(utc_ms(2026, 11, 2, 0) - utc_ms(2026, 10, 20, 0));
    run_for(&bed, 29 * 24);
    assert_eq!(bed.ledger.view().month, "2026-11");
    run_for(&bed, 24);
    assert_eq!(bed.ledger.view().month, "2026-12");
}

#[test]
fn month_clock_a_pause_of_weeks_is_made_up_at_the_second_month_change() {
    // A virtual machine paused from 15 October to 15 December: neither monotonic
    // clock moved; the wall clock is right.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 10, 15, 0));
    bed.clock.step_wall_ms(61 * K7_DAY_MS);
    run_for(&bed, 17 * 24);
    assert_eq!(bed.ledger.view().month, "2026-11");
    run_for(&bed, 30 * 24);
    // The wall clock reads 31 January.
    assert_eq!(month_after_checks(&bed), "2027-01");
    run_for(&bed, 24);
    assert_eq!(bed.ledger.view().month, "2027-02");
}

#[test]
fn month_clock_a_restart_takes_the_wall_clocks_month_and_an_old_backup_counts_nothing() {
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 12, 15, 0));
    bed.ledger
        .load(&[counter_row("2026-10", "fleet_polling", "data", 5, 5, 5)]);
    assert_eq!(bed.ledger.view().month, "2026-12");
    assert_eq!(bed.sent(RequestCategory::Data), 0);
}

// ---- Real sleep -------------------------------------------------------------

/// The calendar month the host's clock is in.
fn calendar_month(bed: &LedgerBed) -> String {
    MonthSpan::containing(bed.clock.wall_now_ms().expect("wall"))
        .expect("month")
        .key
}

#[test]
fn month_clock_nightly_sleep_opens_every_month_on_its_first_day() {
    // Awake from 06:00 to 22:00 UTC for 90 days, from 5 November.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 11, 5, 6));
    for night in 0..90 {
        for hour in 0..16 {
            bed.clock.advance(HOUR);
            bed.ledger.refresh_month();
            assert_eq!(bed.ledger.view().month, calendar_month(&bed), "day {night}, hour {hour}");
        }
        bed.clock.suspend(8 * HOUR);
        bed.ledger.refresh_month();
        assert_eq!(bed.ledger.view().month, calendar_month(&bed), "after night {night}");
    }
    assert_eq!(bed.ledger.view().month, "2027-02");
}

#[test]
fn month_clock_ten_days_of_suspend_over_a_month_boundary_delay_nothing() {
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 10, 27, 0));
    bed.clock.suspend(10 * 24 * HOUR);
    bed.ledger.refresh_month();
    assert_eq!(bed.ledger.view().month, "2026-11");
    // To 30 November 23:00.
    run_for(&bed, 25 * 24 - 1);
    assert_eq!(bed.ledger.view().month, "2026-11");
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2026-12");
}

// The two system-clock tests cannot show that time asleep is counted: a clock
// that stops during sleep passes them too. Only a real suspend shows that.

#[cfg(target_os = "linux")]
#[test]
fn month_clock_linux_continuous_time_does_not_run_backwards() {
    let first = SystemCollectorClock.continuous_now();
    assert!(first > Duration::ZERO);
    assert!(SystemCollectorClock.continuous_now() >= first);
}

#[cfg(target_os = "macos")]
#[test]
fn month_clock_macos_continuous_time_does_not_run_backwards() {
    let first = SystemCollectorClock.continuous_now();
    assert!(first > Duration::ZERO);
    assert!(SystemCollectorClock.continuous_now() >= first);
}

// ---- A lead that was refused -----------------------------------------------

#[test]
fn month_clock_a_refused_lead_does_not_let_a_later_wrong_date_open_two_months() {
    // A virtual machine paused from 27 October to 6 November.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 10, 27, 0));
    bed.clock.step_wall_ms(10 * K7_DAY_MS);
    bed.ledger.refresh_month();
    // To 5 December by the wall clock, which then jumps 40 days ahead.
    run_for(&bed, 29 * 24);
    assert_eq!(bed.ledger.view().month, "2026-11");
    bed.clock.step_wall_ms(40 * K7_DAY_MS);
    // The month changes on 11 December; corrected on 20 December.
    run_for(&bed, 15 * 24);
    assert_eq!(month_after_checks(&bed), "2026-12");
    bed.clock.step_wall_ms(-40 * K7_DAY_MS);
    run_for(&bed, 12 * 24 - 1);
    assert_eq!(bed.ledger.view().month, "2026-12");
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2027-01");
}

#[test]
fn month_clock_a_date_a_few_days_ahead_is_not_taken_at_the_first_change() {
    // The wall clock is six days ahead from 25 November and stays so.
    let bed = LedgerBed::fleet(1_000, utc_ms(2026, 11, 25, 0));
    bed.clock.step_wall_ms(6 * K7_DAY_MS);
    run_for(&bed, 6 * 24);
    assert_eq!(bed.ledger.view().month, "2026-12");
    // To 31 December 23:00 by the true date: December is not cut short.
    run_for(&bed, 31 * 24 - 1);
    assert_eq!(bed.ledger.view().month, "2026-12");
    run_for(&bed, 1);
    assert_eq!(bed.ledger.view().month, "2027-01");
}

// ---- The forecast -------------------------------------------------------------

/// 15,000 data reads are 30 US dollars.
fn thirty_dollars(bed: &LedgerBed) -> CostEstimate {
    for _ in 0..15_000 {
        bed.ledger.record_completed(RequestCategory::Data, true);
    }
    bed.ledger.view().estimate.expect("Fleet estimate")
}

#[test]
fn month_clock_the_forecast_after_a_jump_uses_the_ledgers_own_time() {
    let bed = LedgerBed::fleet(5_000, utc_ms(2026, 10, 31, 0));
    bed.clock.step_wall_ms(2 * K7_DAY_MS);
    bed.ledger.refresh_month();
    let estimate = thirty_dollars(&bed);
    assert_eq!(estimate.gross_cents, 3_000);
    assert_eq!(estimate.projected_cents, Some(3_100));
}

#[test]
fn month_clock_the_forecast_is_never_below_the_charge_once_the_month_is_over() {
    let bed = LedgerBed::fleet(5_000, utc_ms(2026, 10, 31, 23));
    // Read before the next check has changed the month.
    bed.clock.advance(Duration::from_secs(10 * 24 * 60 * 60));
    let estimate = thirty_dollars(&bed);
    assert_eq!(estimate.projected_cents, Some(3_000));
}
