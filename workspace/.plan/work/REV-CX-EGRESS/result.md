## RESULT REV-CX-EGRESS
status: done
summary: Changes required on `a57b78d5..ef5cf5cc`. One P1 and one P2.
changes: `.plan/work/REV-CX-EGRESS/findings.md`, `.plan/work/REV-CX-EGRESS/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check a57b78d5..ef5cf5cc` passed. Source inspection only.
risks: A refresh cut at its own deadline can strand the Fleet grant if Tesla already rotated the token.
questions_for_g: none

### Findings

- **P1** `src/api/fleet_api/egress.rs:63` and `:217`. A wall-clock rollback between the egress and gate readings can produce a permit deadline later than the signed or drive-grace end. If the wall clock then advances past the real end before the controller sweeps, the completion check can still return a late Fleet body to its caller.
- **P2** `src/api/fleet_api/egress.rs:195` and `src/auth/fleet_credentials.rs:1042`. The completion check can replace a proven-unsent refresh failure with a timeout or transport error. The Hub then leaves the still-valid stored pair fenced and can require an owner reconnect.
- Fleet refresh and authorisation-code redemption both pass through the recheck. Their separate exchange allowance can still let a credential response reach the vault after the collection deadline. If Tesla rotates a refresh token and the response is cut at the exchange deadline, the successor is discarded and the old encrypted pair remains fenced. A cut during code redemption leaves any previous grant in place. Partner calls use a temporary bearer and cannot rotate the Hub’s Fleet grant.
- Fresh sends outside an open window are still refused before connection. For grants without drive grace, admission and in-time success follow the baseline. Late completion and the P2 failure case differ.
