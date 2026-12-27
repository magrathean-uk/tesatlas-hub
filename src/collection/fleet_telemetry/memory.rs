// SPDX-License-Identifier: AGPL-3.0-only

//! What the replay keeps aside when the car is lost: the energy counter, and
//! the gear and odometer of then. None is stored again as a reading until a
//! later one confirms it.

use crate::lifecycle::counter_restarted;

#[derive(Default)]
pub(super) struct AcrossLoss {
    /// The counter the car last stated since it was last lost.
    counter: Option<f64>,
    /// A charge that was running or paused at a loss, until the car states its
    /// charging state, drives or counts on.
    charging: Option<Charge>,
    /// The counter of a charge that had ended, completed or unplugged, at a
    /// loss, or that the car has driven away from since, until another is
    /// stated.
    ended: Option<f64>,
    /// The drive gear stated before a loss, until the car states a gear, is
    /// plugged in or moves.
    gear: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct Charge {
    counter: f64,
    /// The odometer with the time the car stated it.
    odometer: Option<(f64, i64)>,
}

impl AcrossLoss {
    /// What the car stated when it was lost. A second loss with nothing stated
    /// in between changes nothing.
    pub(super) fn lost(
        &mut self,
        charging: bool,
        ended: bool,
        odometer: Option<(f64, i64)>,
        gear: Option<&'static str>,
    ) {
        self.gear = gear.or(self.gear);
        if let Some(counter) = self.counter.take() {
            if charging {
                self.charging = Some(Charge { counter, odometer });
            }
            if ended {
                self.ended = Some(counter);
            }
        }
    }

    /// The car speaks for its charge again. It has not stated the counter
    /// anew if that has not changed, so it is still the last one stated.
    pub(super) fn state_stated(&mut self) {
        if let Some(charge) = self.charging.take() {
            self.counter.get_or_insert(charge.counter);
        }
    }

    /// A car that moves has ended the charge kept of it.
    pub(super) fn car_went_on(&mut self) {
        if let Some(charge) = self.charging.take() {
            self.ended = Some(self.counter.unwrap_or(charge.counter));
        }
    }

    pub(super) fn forget_gear(&mut self) {
        self.gear = None;
    }

    /// The gear to restore now that the car moves.
    pub(super) fn moving_again(&mut self) -> Option<&'static str> {
        self.gear.take()
    }

    /// A counter the car states, also one that no reading takes.
    pub(super) fn counter_stated(&mut self, counter: f64) {
        self.counter = Some(counter);
    }

    /// Whether this is the counter of a charge that ended before the car was
    /// lost, sent again. The car has stated it all the same: a charge that goes
    /// on from it can be lost before it rises.
    pub(super) fn is_old(&mut self, counter: f64) -> bool {
        self.counter_stated(counter);
        if self.ended == Some(counter) {
            return true;
        }
        self.ended = None;
        false
    }

    /// Some when the counter has risen since a loss during a charge, which shows
    /// that the car is charging, with the odometer of that loss and its time. A
    /// repeated value shows nothing. A counter that has restarted is another
    /// charge's, so what was kept of the old one goes.
    pub(super) fn shows_charging(&mut self, counter: f64) -> Option<Option<(f64, i64)>> {
        if self.charging.is_some_and(|before| counter_restarted(before.counter, counter)) {
            self.charging = None;
        }
        self.charging.take_if(|before| counter > before.counter).map(|charge| charge.odometer)
    }
}
