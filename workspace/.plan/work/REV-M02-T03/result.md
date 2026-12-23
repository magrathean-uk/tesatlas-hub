## RESULT REV-M02-T03
status: done
summary: verdict: changes-required
  reviewed: b8fa842
  Six blocking findings. Read-only sandbox prevents writing findings.md; findings supplied inline under the permitted fallback.
changes: none
verification: git diff --check task/M01-T06-admit-v1v2...b8fa842 PASS; clean-development doctor FAIL (dead/unverifiable lifecycle-lock owner), no repair attempted; no builds or tests run
risks: Findings established by source tracing; coordinator’s test results were not independently rerun
questions_for_g: none

### Findings

1. **Blocking - resume bypasses the consumption anchor.** `src/collection/window/controller.rs:689`: active resume never reads the external anchor. Restore an Open snapshot from epoch 1 after closing it and trusting epoch 2: the old window resumes despite the newer keychain anchor. Missing or unreadable anchors also permit resume. Required fix: validate the external epoch and consumption state before resuming; reject restored or unverifiable authority. Cover an active snapshot restored after a trust reset.

2. **Blocking - persisted grant changes can extend collection without a signature.** `src/collection/window/state.rs:226` loads an unsigned `GrantBody`, checking only the state format. `src/collection/window/controller.rs:730` reopens the gate without checking its signature, host, body digest or consistency with the ledger. Changing only persisted `expires_at` can extend collection beyond the signed expiry while leaving the ledger intact. Required fix: retain and verify the signed grant and reconcile state with consumption and close records before reopening. Reject parseable but inconsistent state.

3. **Blocking - resume opens before validating the clock offset.** `src/collection/window/controller.rs:719`: resume sets the next NTP check as due but immediately opens the gate at line 730. Permits are available before the first tick even when the probe would fail or report an excessive offset. Required fix: complete the offset check before reopening; test immediate permit refusal after restart with an unavailable or out-of-bound offset.

4. **Blocking - restart replaces the original monotonic deadline.** `src/collection/window/controller.rs:717` recalculates the remaining duration solely from current wall time. For a 60-second grant, advance 59 seconds, roll wall time back four seconds, tick and restart. The tolerated rollback passes, but resume grants another five seconds although the original monotonic deadline is one second away. Required fix: persist the original deadline using a boot-scoped, sleep-counting monotonic clock, or fail closed when it cannot be established. Test this rollback-and-restart sequence.

5. **Blocking - a published grant can become voidable after a publication failure.** `src/collection/window/issuer.rs:355` publishes before appending `Issued` at line 358. A crash between these operations, or a directory-sync failure after rename (`src/collection/window/ledger.rs:152`), leaves a valid grant file with only a reservation recorded. `issuer.rs:373` then permits voiding it, allowing an overlapping grant for another host while the first remains valid. Required fix: keep potentially published reservations non-voidable until recovery establishes a safe outcome. Cover failures after rename and before the `Issued` append.

6. **Blocking - observed expiry is not latched closed.** `src/collection/window/gate.rs:149` returns `WindowClosed` without clearing the open window or cancelling permits. If wall time crosses expiry and subsequently moves back before a supervisor sweep, another permit succeeds while monotonic time remains before its deadline. Required fix: latch closure and cancel outstanding cancellable permits when either deadline is observed; verify that a subsequent clock rollback cannot reopen the gate.

Rule 1: no apparent copied/adapted-code indicators or foreign attribution markers found in the changed files. No TeslaMate source was opened. No logging calls exposing secrets or grant material were found.

The R1 field interpretation and added `claim_lost` reason introduce no separate defect. The clock and trust-epoch interpretations require the fixes above.
