## RESULT ISS-A1332
status: done-unverified
summary: Fixed the one P2 (REV-CX-R5): the 1.4.0 drive page and single-drive routes now read totals and elevation coverage in one SQLite read transaction (7507f5cc); the 1.3.0 path is unchanged.
  New store test commits a terrain recompute between the two reads via a test hook and expects the pre-write totals and coverage for both page and item.
  No numbered migration: the review says the existing startup step already creates the coverage table on existing stores.
  Unverified per rule 13: lane entry 1 was killed while queued (exit 143), lane entry 2 timed out at 1200 s without a slot (exit 124).
  Details and the lead's rerun plan: .plan/work/ISS-A1332/notes.md (Review repair); script: hub/.plan/work/ISS-A1332/repair/lane.sh
changes: src/storage/db/observations_and_lifecycle.rs, src/api/server/history_routes.rs, src/storage/db/projection_helpers.rs, src/storage/db/tests/b3_c9_ca.rs, .plan/work/ISS-A1332/notes.md
verification: rustfmt --edition 2024 on src/api/server/history_routes.rs applied; cargo check --locked --all-targets, fail-before run and focused tests (design_later_32_, public_history) not run (no lane slot); clippy not run
risks: Never compiled; small chance of a type or borrow error (for example the transaction or statement lifetimes in public_drives_page).
  The fail-before step in repair/lane.sh swaps observations_and_lifecycle.rs for repair/naive.rs and copies it back afterwards; if the job is killed mid-run, check the worktree is clean.
  drive_elevation_coverage is now #[cfg(test)]; nothing outside tests calls it in this branch, so a caller that main has added since would break at integration.
questions_for_g: none
