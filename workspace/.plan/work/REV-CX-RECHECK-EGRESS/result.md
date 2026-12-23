## RESULT REV-CX-RECHECK-EGRESS
status: done
summary: Reviewed the frozen repair at `18a4d0cb`. The diff stays within the two authorised files.
changes: `.plan/work/REV-CX-RECHECK-EGRESS/findings.md`, `.plan/work/REV-CX-RECHECK-EGRESS/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check` passed. No builds or tests run.
risks: A premature timeout can lose a rotated refresh token and leave the credential fenced.
questions_for_g: none

### Findings

**Verdict: changes required**

- **P1 OPEN** (`src/api/fleet_api/egress.rs:242–245`). The original single backward step is covered. If the wall clock reads T-5 before the gate, T-8 at the gate and T-5 after it, the eight-second budget becomes a deadline of T+3. A complete ordinary response at T+1 can still pass before the other cuts fire.
- **P2 CLOSED** (`src/api/fleet_api/egress.rs:211–221`). When the refresh send returns `RequestNotSent` as it completes, the result reaches the receipt handler and can release the input fence.
- **Exchange completion confirmed.** Fleet refresh, Fleet code redemption and Legacy exchanges keep the complete response when the send future wins the select. Both code-redemption paths still apply their existing checks before storage.
- **New P2** (`src/api/fleet_api/egress.rs:176–191,242–245`). With 100 seconds left in the window, the gate grants 160 seconds for an exchange. A backward step of 180 seconds just after the gate read sets the repaired wall deadline 20 seconds before the original reading. If Tesla rotates the token while the clock is stepped back and the clock is corrected before the body arrives, the periodic check can time out the refresh while the window is still open. The baseline would continue reading.
