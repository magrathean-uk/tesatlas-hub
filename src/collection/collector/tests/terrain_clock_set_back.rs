// SPDX-License-Identifier: AGPL-3.0-only

//! Failures recorded while the host clock was ahead must not hold back terrain
//! work once the clock is right again.

use super::*;

const YEAR_MS: i64 = 365 * 86_400_000;
const LONGEST_RETRY_MS: i64 = 30 * 86_400_000;

#[tokio::test]
async fn a_failure_recorded_while_the_clock_was_ahead_is_retried_once_it_is_right() {
    let _pass_serial = super::super::TERRAIN_PASS_TEST_SERIAL.lock().await;
    let (_dir, store, vehicle) = fixture(false);
    seed(&store, vehicle, vec![point(1, 1, 0, 20)]);
    let clock = Arc::new(ManualClock::new());
    let source = Source::new(&clock);
    // A local failure opens the breaker and is remembered for the tile.
    source.script("N10E020", Script::Quota);
    let mut state = TerrainWorkerState::default();
    clock.set(T1 + YEAR_MS);
    assert_eq!(pass(&store, &source, &mut state).await.failed, 1);
    assert!(state.breaker_open_until(T1 + YEAR_MS).is_some());

    clock.set(T1);
    source.script("N10E020", Script::Value(5));
    assert_eq!(state.breaker_open_until(T1), None);
    let report = pass(&store, &source, &mut state).await;
    assert_eq!((report.failed, report.filled), (0, 1));
    assert_eq!(elevation(&store, vehicle, 1), Some(5));
    assert_eq!(state.breaker.lock().unwrap().state, BreakerState::Closed);
}

#[tokio::test]
async fn only_a_retry_beyond_every_schedule_is_brought_forward() {
    let _pass_serial = super::super::TERRAIN_PASS_TEST_SERIAL.lock().await;
    for (due, filled) in [(T1 + LONGEST_RETRY_MS, 0), (T1 + LONGEST_RETRY_MS + 1, 1)] {
        let (_dir, store, vehicle) = fixture(false);
        seed(&store, vehicle, vec![point(1, 1, 0, 20)]);
        plant(&store, vehicle, 1, "failed", None, due);
        let source = Source::new(&Arc::new(ManualClock::new()));
        let before = provenance(&store, vehicle, 1);
        let report = pass(&store, &source, &mut TerrainWorkerState::default()).await;
        assert_eq!(report.filled, filled);
        assert_eq!(provenance(&store, vehicle, 1) == before, filled == 0);
    }
}
