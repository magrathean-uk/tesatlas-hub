## RESULT REV-CX-M03-T22
status: done
summary: verdict: changes-required
  reviewed: 2922820
  No: exact parity is not guaranteed for either client, and a failed second-window handback write can leave the first window's stale head served.
changes: none
verification: PASS - git diff 957a30c..2922820, frozen git show inspection, and git diff --check 957a30c..2922820. No builds or tests run.
risks: Inspection only; read-only sandbox prevented progress.md and evidence writes.
questions_for_g: none
### Findings

1. **P1 - A failed coverage handback write leaves a stale head served after the second window.** `src/storage/db/collection_coverage.rs:569` ignores open coverage rows when computing the serving digest. The controller's handback write is best effort (`src/collection/window/controller.rs:628`): if it fails, for example through SQLite contention, the ledger and controller still close the window. After a successfully published first window, the digest therefore remains unchanged, and `src/import/source_db/importer/physical_kept.rs:195` returns `Current` without publishing the second window's rows. Fresh clients receive the old snapshot and existing clients can receive `no_op`. **Fix:** reconcile the ledger's handbacks into coverage before checking `Current`; refuse unreconciled heads and retry publication after reconciliation. Add a served-pack regression with a failed second-window coverage write and no intervening import.

2. **P1 - Valid charge samples are still silently omitted.** `src/import/source_db/importer/physical_route.rs:554` returns `None` when energy added, charger power or ideal range is absent; `:346` skips the sample and publishes successfully. The lifecycle accepts and stores these rows (`src/runtime/lifecycle/drive_and_charge.rs:1939` and `:2249`). Consequently, neither client receives exactly the stored samples after handback. This is unchanged REV-CX-M03-T21 finding 2. **Fix:** establish a supported representation that preserves these samples, with served-pack regressions for each absent field. If the frozen schema cannot represent them, resolve that design constraint before claiming parity.

### For the backlog

- The two-window drive test imports at `src/import/source_db/importer/seam_physical_route_handback_tests.rs:165` before opening its second window; the charge test covers only one window. Add uninterrupted two-window coverage for both data families.
