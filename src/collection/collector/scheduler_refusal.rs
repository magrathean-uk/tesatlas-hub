// SPDX-License-Identifier: AGPL-3.0-only

// Coming back from a refusal of the Owner API. A 410, or a 403 that refuses the
// account, can be a passing fault at Tesla, so an account refused on the wire is
// asked about again with one vehicle list: ten minutes after the refusal, again an
// hour later and then every six hours, or at the owner's retry at most once an
// hour. The first list Tesla accepts resumes collection. Such a list is a check.
//
// A refusal that returns within one period of a resume starts at the six hours,
// so refusal and acceptance in turns cannot repeat the short waits. The most
// checks that unattended asking makes in 24 hours is eight: each refusal returns
// just after that period, and Tesla refuses the ten-minute check and accepts the
// next. Refusals that return sooner make four a day, five in the first 24 hours.
// A check answered 401 may be sent once more after a renewal. Store failures and
// crashes, which can lose the record of a check, are outside these numbers.
//
// Which wait is running is held in memory. No column stores it: a start reads it
// back from how far the stored probe time is from the refusal. A list that fell
// due long after the refusal is followed by the six hours, which keeps the two
// apart: under five hours for the hour's wait, seven and more for the slow one.
// So the stored time moves only for a list that was sent: the wait after one that
// could not be sent is held in memory. A clock found behind the refusal moves the
// refusal's time back with it.
//
// A refusal that the credential unit raised itself (the token endpoint, a spent
// or dead refresh token) has no probe time and is never asked about: sending
// those again can end the owner's sign-in. The stored probe time is what tells
// the two apart, also after a restart. When the unit only asks for a new sign-in
// while its access token still works, the list goes on with that token.

/// The wait before the first list after a refusal: long enough not to press a
/// service that refuses, short enough that a brief fault costs minutes.
const K_REFUSAL_FIRST_PROBE: Duration = Duration::from_secs(10 * 60);

/// The wait between the first list and the second.
const K_REFUSAL_SECOND_PROBE: Duration = Duration::from_secs(60 * 60);

/// A first list sent this long after the refusal, or later, is followed by the
/// slow wait at once.
const K_REFUSAL_SECOND_UNTIL: Duration = Duration::from_secs(4 * 60 * 60);

/// A stored probe time less than this after the refusal: no list has been asked.
/// Between the ten minutes and the hour.
const K_REFUSAL_STORED_UNASKED: Duration = Duration::from_secs(45 * 60);

/// A stored probe time this far after the refusal, or further, is a slow wait.
const K_REFUSAL_STORED_SLOW: Duration = Duration::from_secs(5 * 60 * 60 + 30 * 60);

/// The wait between lists while the refusal lasts, four a day. It is the bound a
/// stored account probe deadline loads with.
const K_REFUSAL_PROBE: Duration = K_BILLING_PROBE;

/// The least time between a list and the next one the owner may ask for.
const K_REFUSAL_OWNER_SPACING: Duration = Duration::from_secs(60 * 60);

/// How soon a list is asked again when the credential unit could not send it.
/// A restart forgets this wait.
/// One that left the machine waits the whole period, whatever came back.
const K_REFUSAL_UNSENT: Duration = Duration::from_secs(5 * 60);

/// The wait that the armed probe time of a refusal ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum RefusalStep {
    /// The first wait: no list has been asked since the refusal.
    #[default]
    Unasked,
    /// The hour after the first list.
    AskedOnce,
    /// The six hours.
    Slow,
}

impl VehicleScheduler {
    /// Schedule the list probe of a refusal that was just entered from an answer
    /// on the wire. A refusal that returns within one period of a resume waits the
    /// whole period: a list that is accepted while the cars' reads are refused
    /// must not restart the short waits each time.
    fn arm_refusal_probe(&mut self, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused {
            return;
        }
        let relapsed = self
            .account
            .refusal_relapse_until
            .is_some_and(|until| now < until);
        let (step, wait) = if relapsed {
            (RefusalStep::Slow, K_REFUSAL_PROBE)
        } else {
            (RefusalStep::Unasked, K_REFUSAL_FIRST_PROBE)
        };
        self.account.refusal_step = step;
        self.account.refusal_unsent_until = None;
        self.account.next_account_probe = Some(deadline_after(now, wait));
    }

    /// The credential unit stopped the account: nothing more is asked.
    fn end_refusal_probe(&mut self) {
        if self.account.state == AccountState::OwnerApiRefused {
            self.account.next_account_probe = None;
            self.account.probe_time_of_the_tick = None;
        }
    }

    /// A stored resume, read at a start: a refusal within one period of it still
    /// waits the whole period.
    fn restore_refusal_relapse(&mut self, now: Instant, wall_ms: i64) {
        if self.account.state != AccountState::Collecting
            || self.account.state_reason != "owner_api_resumed"
        {
            return;
        }
        // A clock set backwards since then counts as no time passed.
        let age = wall_ms.saturating_sub(self.account.state_since_ms).max(0);
        let age = Duration::from_millis(u64::try_from(age).unwrap_or(0));
        self.account.refusal_relapse_until = K_REFUSAL_PROBE
            .checked_sub(age)
            .map(|left| deadline_after(now, left));
    }

    /// The wait that follows a list which has just gone out, and the step it
    /// begins.
    fn wait_after_refusal_list(&mut self) -> Duration {
        let wall_ms = self.wall_or_last();
        // The clock was ahead at the refusal. The age is unknown, and a probe time
        // counted from the old refusal time would read as a shorter wait.
        let set_back = wall_ms < self.account.state_since_ms;
        if set_back {
            self.account.state_since_ms = wall_ms;
        }
        let age = wall_ms.saturating_sub(self.account.state_since_ms);
        let age = Duration::from_millis(u64::try_from(age).unwrap_or(0));
        let (step, wait) = if !set_back
            && self.account.refusal_step == RefusalStep::Unasked
            && age < K_REFUSAL_SECOND_UNTIL
        {
            (RefusalStep::AskedOnce, K_REFUSAL_SECOND_PROBE)
        } else {
            (RefusalStep::Slow, K_REFUSAL_PROBE)
        };
        self.account.refusal_step = step;
        wait
    }

    /// A stored refusal, read at a start: the step that its probe time ends. A
    /// time before the refusal counts as slow.
    fn restore_refusal_step(&mut self, since_ms: i64, probe_ms: Option<i64>) {
        let ahead = probe_ms
            .and_then(|probe| u64::try_from(probe.saturating_sub(since_ms)).ok())
            .map(Duration::from_millis);
        self.account.refusal_step = match ahead {
            Some(ahead) if ahead < K_REFUSAL_STORED_UNASKED => RefusalStep::Unasked,
            Some(ahead) if ahead < K_REFUSAL_STORED_SLOW => RefusalStep::AskedOnce,
            _ => RefusalStep::Slow,
        };
    }

    /// The probe's list left the machine: the next one is the following step's
    /// wait away, whatever the answer, also when it reaches the scheduler as "no token available".
    fn refusal_probe_sent(&mut self, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused
            || self.account.next_account_probe.is_none_or(|due| due > now)
        {
            return;
        }
        let next = deadline_after(now, self.wait_after_refusal_list());
        self.account.next_account_probe = Some(next);
        // The list went out whatever the tick's commit does.
        self.account.probe_time_of_the_tick = Some(next);
    }

    /// The probe's list failed and the probe is still owed (one the loop sent
    /// already has its next time): the state stays. A list the credential unit
    /// could not send is asked again soon; the step and the probe time stay.
    fn refusal_probe_failed(&mut self, class: ErrorClass, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused
            || self.account.next_account_probe.is_none_or(|due| due > now)
        {
            return;
        }
        if class == ErrorClass::AuthWait {
            self.account.refusal_unsent_until = Some(deadline_after(now, K_REFUSAL_UNSENT));
            return;
        }
        let next = deadline_after(now, self.wait_after_refusal_list());
        self.account.next_account_probe = Some(next);
        self.account.probe_time_of_the_tick = Some(next);
    }

    /// The owner's retry of a refused account: one list at once, unless one went
    /// out within the last hour. The step and the probe time say when that was, so
    /// the limit holds across a restart. A retry before the first list takes its
    /// place. Returns whether a list was asked for.
    fn ask_refusal_probe(&mut self, now: Instant) -> bool {
        let Some(due) = self.account.next_account_probe else {
            return false;
        };
        let ahead = due.saturating_duration_since(now);
        let asked_lately = match self.account.refusal_step {
            RefusalStep::Unasked => false,
            // The hour that runs is the hour since the last list.
            RefusalStep::AskedOnce => !ahead.is_zero(),
            RefusalStep::Slow => ahead > K_REFUSAL_PROBE.saturating_sub(K_REFUSAL_OWNER_SPACING),
        };
        if asked_lately {
            return false;
        }
        self.account.refusal_unsent_until = None;
        self.account.next_account_probe = Some(due.min(now));
        true
    }

    /// Tesla accepted the probe's list: the account collects again. When the
    /// refusal was that every car was refused, those pauses end with it, because
    /// no car could otherwise be read again.
    fn resume_from_refusal(&mut self, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused
            || self.account.next_account_probe.is_none()
        {
            return;
        }
        let wall_ms = self.wall_or_last();
        self.account.state = AccountState::Collecting;
        self.account.state_reason = "owner_api_resumed";
        self.account.state_since_ms = wall_ms;
        self.account.next_account_probe = None;
        self.account.probe_time_of_the_tick = None;
        self.account.refusal_relapse_until = Some(deadline_after(now, K_REFUSAL_PROBE));
        tracing::info!(
            target: "collector.decision",
            vehicle = "account",
            from = AccountState::OwnerApiRefused.code(),
            to = AccountState::Collecting.code(),
            reason = "owner_api_resumed",
            gated = false,
            "collector transition"
        );
        let collected: Vec<(VehicleId, VehicleHold)> = self
            .vehicles
            .iter()
            .filter(|(_, vehicle)| !vehicle.is_inactive())
            .map(|(id, vehicle)| (*id, vehicle.hold))
            .collect();
        if collected
            .iter()
            .all(|(_, hold)| *hold == VehicleHold::Paused(PauseReason::AccessRefused))
        {
            for (id, _) in collected {
                self.release_hold(id, "owner_api_resumed", now);
            }
        }
    }
}
