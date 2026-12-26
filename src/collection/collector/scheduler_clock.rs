// SPDX-License-Identifier: AGPL-3.0-only

// The scheduler's clock seam (C3 R2, R25): the production clock and the test
// clock.

/// The only source of time for scheduling (C3 R2). Monotonic instants drive
/// every due time; wall time is read only for stored values. Tests step the two
/// apart.
///
/// There are two monotonic readings. `mono_now` stops while the host is asleep,
/// which the gap detection needs. `continuous_now` counts that time too: the
/// Fleet month runs on it (C3 R25).
trait CollectorClock: Send + Sync {
    fn mono_now(&self) -> Instant;
    fn wall_now_ms(&self) -> Result<i64, CollectorError>;
    /// Monotonic time from an unspecified origin that also counts time asleep.
    fn continuous_now(&self) -> Duration;
}

/// The production clock: `tokio::time::Instant::now()` and the system wall
/// clock through `current_epoch_millis`.
struct SystemCollectorClock;

impl CollectorClock for SystemCollectorClock {
    fn mono_now(&self) -> Instant {
        Instant::now()
    }

    fn wall_now_ms(&self) -> Result<i64, CollectorError> {
        current_epoch_millis()
    }

    /// `CLOCK_BOOTTIME` on Linux. Darwin's `CLOCK_MONOTONIC` counts sleep, as the
    /// window clock relies on (`window/clock.rs`).
    fn continuous_now(&self) -> Duration {
        #[cfg(target_os = "linux")]
        let id = rustix::time::ClockId::Boottime;
        #[cfg(not(target_os = "linux"))]
        let id = rustix::time::ClockId::Monotonic;
        let now = rustix::time::clock_gettime(id);
        // Neither clock reads below zero.
        Duration::new(
            u64::try_from(now.tv_sec).unwrap_or(0),
            u32::try_from(now.tv_nsec).unwrap_or(0),
        )
    }
}

/// A test clock whose wall time can be stepped apart from its monotonic time.
/// The state is the running-time reading, the wall time and the time asleep.
#[cfg(test)]
struct ManualClock {
    origin: Instant,
    state: std::sync::Mutex<(Instant, i64, Duration)>,
}

#[cfg(test)]
impl ManualClock {
    fn new(mono: Instant, wall_ms: i64) -> Arc<Self> {
        Arc::new(Self {
            origin: mono,
            state: std::sync::Mutex::new((mono, wall_ms, Duration::ZERO)),
        })
    }

    /// Advance all clocks together, as running time does.
    fn advance(&self, by: Duration) {
        let mut state = self.state.lock().expect("clock lock");
        state.0 += by;
        state.1 += i64::try_from(by.as_millis()).expect("test duration");
    }

    /// Running time without the wall clock: both monotonic readings move.
    fn advance_mono(&self, by: Duration) {
        self.state.lock().expect("clock lock").0 += by;
    }

    /// The host sleeps: the wall clock and the continuous reading move on, the
    /// running-time reading does not.
    fn suspend(&self, by: Duration) {
        let mut state = self.state.lock().expect("clock lock");
        state.1 += i64::try_from(by.as_millis()).expect("test duration");
        state.2 += by;
    }

    /// Step the wall clock, forward or back, leaving the monotonic clocks alone,
    /// as a wrong date, its correction or a paused virtual machine does.
    fn step_wall_ms(&self, delta_ms: i64) {
        self.state.lock().expect("clock lock").1 += delta_ms;
    }
}

#[cfg(test)]
impl CollectorClock for ManualClock {
    fn mono_now(&self) -> Instant {
        self.state.lock().expect("clock lock").0
    }

    fn wall_now_ms(&self) -> Result<i64, CollectorError> {
        Ok(self.state.lock().expect("clock lock").1)
    }

    fn continuous_now(&self) -> Duration {
        // `mono` holds the running time; `advance` and `advance_mono` move it.
        let state = self.state.lock().expect("clock lock");
        state.0.saturating_duration_since(self.origin) + state.2
    }
}
