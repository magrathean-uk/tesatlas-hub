## RESULT REV-CX-WINDOW-DRIVE-GRACE
status: done
summary: Changes required for Hub `1da0d422` against `4173bbbd`. Seven findings, including two authority failures.
changes: `.plan/work/REV-CX-WINDOW-DRIVE-GRACE/findings.md`, `.plan/work/REV-CX-WINDOW-DRIVE-GRACE/progress.md`
verification: `git show`, `git diff 4173bbbd..1da0d422` and `git grep` completed the source review. `git diff --check 4173bbbd..1da0d422` passed.
risks: Static review only. No build or tests run. Compatibility for grants 21 and 22 was checked from the base format without reading the live files.
questions_for_g: none

### Findings

- P1 `src/collection/window/gate.rs:84` - A stale driving sample can grant collection past expiry when the drive has ended or activity is unreadable. A missed tick can leave those permits available until the grace end.
- P1 `src/collection/window/controller.rs:888` and `:1465` - A different drive can extend or resume grace after the drive that qualified at expiry has ended.
- P2 `src/api/fleet_api/egress.rs:90` - The running collector retains its original permit deadline and stops at signed expiry. Restart backoff can consume the whole grace, which the hand-back can still count as coverage.
- P2 `src/runtime/operator/authority.rs:214` - The Hub-range filter excludes an inherited drive that the live collector is still extending under its imported ID.
- P2 `src/collection/window/gate.rs:212` - A wall-clock step that reaches the grace end closes the gate in memory. A same-boot restart after the clock moves back can reopen it if the controller has yet to persist the close.
- P3 `src/application/main/dispatch.rs:2322` - Standalone `observe` still stops at signed expiry and gets a zero duration when started during resumed grace.
- P3 `src/collection/window/issuer.rs:443` - Adding the reservation gap after grace can overflow for accepted Unix timestamps, causing issuance to panic or miss an overlap.

Source inspection confirms byte-identical canonical JSON when grace is absent, signature coverage when grace is present, and refusal by the older Hub. The usual expiry hand-back path remains wired through grace.
