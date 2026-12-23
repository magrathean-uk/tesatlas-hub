## RESULT REV2-CX-M06-T06
status: done
summary: verdict: changes-required
  reviewed: f0d1703
  Two new blocking findings; earlier findings assessed individually.
changes: .plan/work/REV2-CX-M06-T06/findings.md; .plan/work/REV2-CX-M06-T06/progress.md
verification: PASS frozen-source inspection with git show/git grep and output-file checks; no builds, tests or network.
risks: Static review only; recorded race and memory limits remain; Keychain implementation excluded.
questions_for_g: none

### Findings

1. Blocking: the Mac app can report “Backup finished” using an older generation after a timed-out backup is interrupted.
2. Blocking: Finder metadata consumes the raw directory-entry allowance before filtering, potentially rejecting a valid older backup.
3. Non-blocking: existing accepted race/memory limits remain; a cryptographic construction citation is flagged, with no apparent copied implementation.

Closure: all three T01 blockers are closed. T06 findings 1-5 are closed within the qualifications recorded; finding 6 remains deferred; finding 7 retains the accepted ownership-free publication race.

Full evidence, required fixes and individual closure table: `.plan/work/REV2-CX-M06-T06/findings.md`.
