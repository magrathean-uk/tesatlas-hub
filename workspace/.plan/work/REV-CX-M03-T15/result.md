## RESULT REV-CX-M03-T15
status: done
summary: verdict: changes-required
  reviewed: 1ef564b
  Independent other-vendor review complete; two blocking findings remain at efd3c48.
  Read-only sandbox prevented saving findings.md and progress.md; findings follow.
changes: none
verification: frozen HEAD and clean worktree confirmed; git diff --check PASS; added-line own-code scan PASS, zero markers; no builds or tests run
risks: both findings established by static tracing
questions_for_g: none

### Findings

1. **Blocking: open-drive positions are lost at handback.** `src/storage/db/transaction_helpers.rs:454` reads Hub positions exclusively from `materialised_positions`. Positions of a still-open drive remain in `lifecycle_open_rows`, as written by `src/storage/db/geofences_and_terrain.rs:235`. If the window expires mid-drive and the next import contains the completed source trip, the seam misses these Hub positions; promotion deletes them at `transaction_helpers.rs:216` and replaces the lifecycle state.
   **Required fix:** include the open lifecycle drive and its children in reconciliation, preserving and reparenting kept positions before promotion clears provisional rows. Restored coverage must also include their instants.
   **Test:** collect a drive through the lifecycle path, end the window before the drive closes, then import its completed source counterpart. Assert every in-window Hub position survives once under the winning drive and replay changes nothing. Repeat after restore.
   **Stack check:** unresolved at `efd3c48`; its additional planner also reads only materialised rows, and promotion retains the deletion.

2. **Blocking: replay forgets inherited ownership without Hub positions.** `src/storage/db/transaction_helpers.rs:501` identifies an inherited source-id drive using prior inventory membership or Hub-range children. An inherited drive closed after observations without coordinates can have no such children. The first import keeps its longer Hub extent, then records its id in the import inventory. Replay consequently classifies it as an ordinary imported row and overwrites it with the shorter source copy at `:584`.
   **Required fix:** persist inherited ownership when retaining the stored copy, and consult it on subsequent plans, including the planner before pack creation.
   **Test:** extend and close an inherited drive without Hub-range positions; import a shorter source copy twice. Assert the full stored row and mutation journal remain unchanged after replay.
   **Stack check:** unresolved at `efd3c48`; both planners retain the same classification.

The restore seal’s one-millisecond adjustment correctly includes the last materialised instant. Its test misses the open-drive storage case in finding 1. No suspicious copying or attribution markers were found in the diff; TeslaMate source was not opened.
