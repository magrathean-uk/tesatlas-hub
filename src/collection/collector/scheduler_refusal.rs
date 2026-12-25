// SPDX-License-Identifier: AGPL-3.0-only

// Coming back from a refusal of the Owner API. A 410, or a 403 that refuses the
// account, can be a passing fault at Tesla, so an account refused on the wire is
// asked about again with one vehicle list: an hour after the refusal and then
// every six hours, or at the owner's retry at most once an hour. The first list
// Tesla accepts resumes collection.
//
// A refusal that the credential unit raised itself (the token endpoint, a spent
// or dead refresh token) has no probe time and is never asked about: sending
// those again can end the owner's sign-in. The stored probe time is what tells
// the two apart, also after a restart. When the unit only asks for a new sign-in
// while its access token still works, the list goes on with that token.

/// The wait before the first list after a refusal: long enough not to press a
/// service that refuses, short enough that a brief fault costs an hour.
const K_REFUSAL_FIRST_PROBE: Duration = Duration::from_secs(60 * 60);

/// The wait between lists while the refusal lasts, four a day. It is the bound a
/// stored account probe deadline loads with.
const K_REFUSAL_PROBE: Duration = K_BILLING_PROBE;

/// The least time between a list and the next one the owner may ask for.
const K_REFUSAL_OWNER_SPACING: Duration = Duration::from_secs(60 * 60);

/// How soon a list is asked again when the credential unit could not send it.
/// One that left the machine waits the whole period, whatever came back.
const K_REFUSAL_UNSENT: Duration = Duration::from_secs(5 * 60);

impl VehicleScheduler {
    /// Schedule the list probe of a refusal that was just entered from an answer
    /// on the wire. A refusal that returns within one period of a resume waits the
    /// whole period: a list that is accepted while the cars' reads are refused
    /// must not restart the faster first wait each time.
    fn arm_refusal_probe(&mut self, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused {
            return;
        }
        let relapsed = self
            .account
            .refusal_relapse_until
            .is_some_and(|until| now < until);
        let wait = if relapsed {
            K_REFUSAL_PROBE
        } else {
            K_REFUSAL_FIRST_PROBE
        };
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

    /// The probe's list left the machine: the next one is a period away, whatever
    /// the answer, also when it reaches the scheduler as "no token available".
    fn refusal_probe_sent(&mut self, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused
            || self.account.next_account_probe.is_none_or(|due| due > now)
        {
            return;
        }
        let next = deadline_after(now, K_REFUSAL_PROBE);
        self.account.next_account_probe = Some(next);
        // The list went out whatever the tick's commit does.
        self.account.probe_time_of_the_tick = Some(next);
    }

    /// The probe's list failed and the probe is still owed (one the loop sent is
    /// already a period away): the state stays. A list the credential unit could
    /// not send is asked again soon.
    fn refusal_probe_failed(&mut self, class: ErrorClass, now: Instant) {
        if self.account.state != AccountState::OwnerApiRefused
            || self.account.next_account_probe.is_none_or(|due| due > now)
        {
            return;
        }
        let wait = if class == ErrorClass::AuthWait {
            K_REFUSAL_UNSENT
        } else {
            K_REFUSAL_PROBE
        };
        let next = deadline_after(now, wait);
        self.account.next_account_probe = Some(next);
        self.account.probe_time_of_the_tick = Some(next);
    }

    /// The owner's retry of a refused account: one list at once, unless one went
    /// out within the last hour. The probe time says when that was, so the limit
    /// holds across a restart. Returns whether a list was asked for.
    fn ask_refusal_probe(&mut self, now: Instant) -> bool {
        let Some(due) = self.account.next_account_probe else {
            return false;
        };
        if due.saturating_duration_since(now)
            > K_REFUSAL_PROBE.saturating_sub(K_REFUSAL_OWNER_SPACING)
        {
            return false;
        }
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
