## RESULT REV-CX-M03-T20
status: done
summary: verdict: approve
  reviewed: efc4517
  Both T18 findings are closed. No new correctness findings within scope.
changes: none
verification: PASS - frozen HEAD, clean worktree, git diff --check; own-code scanner reported 0 hits. No builds or tests run.
risks: Read-only sandbox prevented saving findings.md and progress.md; review supplied below. Regression reversal judgements are static.
questions_for_g: none

### Findings

No blocking or non-blocking findings. No required fixes.

| T18 finding | Status | Regression fails if fix reverted |
|---|---|---|
| 1. Promotion restores the wrong phase | Closed | Yes. `seam_repair_handback_promotion_takes_the_phase_from_the_final_state` checks persisted and served Driving on both publications, adopted drive and retained charge samples. |
| 2. Sessions remain unpublished after handback | Closed | Yes. The mid-drive, mid-charge, restore, expiry and operator-close regressions require materialised sessions and children, empty open rows and no duplicate journal entries. |

- `src/storage/db/transaction_helpers.rs:265`: phase follows the assembled sessions, with drive precedence when both remain. Without a retained session, ordinary seeding determines the phase.
- `src/storage/db/collection_coverage.rs:261`: closure shares the handback transaction. Already sealed rows return before another close. Restore sealing closes once and skips closure while a window runs (`:485`).
- `src/collection/window/controller.rs:667` and `src/runtime/operator/admission.rs:225`: controller serialisation and admission’s held host/window locks prevent handback from cutting a newer running window. Lifecycle intake reads durable state within the write transaction. A later session opened by a DEC-097 write remains the accepted exception.
- `src/runtime/lifecycle/drive_and_charge.rs:1838`: drive handback reuses the lack-of-evidence close, including the still checkpoint and standalone stationary tail. Charge closure uses its newest sample, bounded by its start (`:2026`).
- The older admission-mirror event timestamp does not determine either session’s end. A seeded session without Hub reachability evidence retains its last-known phase under the existing derivation rule (`src/runtime/lifecycle/projection.rs:618`).
- The odometer fixture does not conceal a general no-odometer loss: `finalize_drive` retains the displacement fallback (`src/runtime/lifecycle/drive_and_charge.rs:711`), covered by existing tests at `src/runtime/lifecycle/drive_tests.rs:476` and `:488`. Drives below the existing movement threshold remain intentionally discarded, with positions preserved.
- No existing assertion was weakened. The event-count replacement checks the durable lifecycle cursor because applied observations are pruned.
- No suspicious copying, adaptation or new foreign attribution marker appeared in the diff. TeslaMate source was not opened.
