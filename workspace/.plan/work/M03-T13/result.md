## RESULT M03-T13
status: done
summary: Coverage is now written to the store when a window opens and when it hands back. A restore taken inside a window is sealed per vehicle, and import admission mirrors a ledger handback the store lacks. `HubCoverage::for_store` reads a vehicle's windows minus that vehicle's gaps. `seam.rs` and `HubCoverage` did not exist on this base (the M03-T04 branch that carried them is superseded), so I created a minimal `seam.rs` (`for_store`, `intervals`, `contains`) for T14 to build on. Commits 57396c6 and dcb51ac; the verify passed on dcb51ac.
changes: src/storage/db/collection_coverage.rs, src/collection/window/controller.rs, src/runtime/operator/admission.rs, src/import/source_db/seam.rs (new), src/import/source_db/mod.rs (one `pub mod seam;` line, outside the block's file list), src/collection/window/tests/import_seam_coverage.rs (new), src/collection/window/tests.rs (one `mod` line). `supervisor.rs` is unchanged; I confirmed its directory is `src/collection/window/`.
verification:
- `cargo check --locked --tests`, run twice by the verify script: pass.
- `cargo test --locked --lib -- --test-threads=3 import_seam` on dcb51ac: pass, 13 passed and 0 failed. That is my 5 new tests plus the 8 M03-T11 seam tests. Job folder `/Volumes/4TB/dev/jobs/teslatlas-service/M03-T13-verify6`, through hostload, the build lock and `run-worktree.sh`.
- An earlier run on 57396c6 failed my 5 new tests with a store setup error (the store refused a non-private data directory). I fixed that in the tests only and re-ran as above.
- `verify-provenance.py`, `verify-repository-layout.py`, `verify-name-policy.py --strict` and `verify-own-code.py`: pass. No manifest edit was needed.
- Tests per acceptance line, all through the real controller and store:
  - Open, handback and two windows: `import_seam_restore_keeps_the_cutoff`.
  - Restore with a window open: `import_seam_restored_open_window_is_sealed_per_vehicle`. It covers the service-start seal, the admission seal, and a host with its own window open not being sealed.
  - Import copying a missing handback: `import_seam_missing_store_handback_is_mirrored`.
  - New host: `import_seam_new_host_sees_the_cutoff`.
  - Gaps: `import_seam_coverage_subtracts_that_vehicles_gaps`.
risks:
- A store older than schema v80 has no coverage table, so admission skips the mirror there. The next admission after migration mirrors the handbacks. A window opened on such a store before migration is not recorded until its handback.
- A restored window with no Hub-range row for a vehicle gives that vehicle no coverage, because it is sealed at the window's open time.
- A window that opens before `hub.sqlite` exists writes no open row. Its handback is mirrored at the next admission.
questions_for_g: Settled open points, please confirm: (1) size M holds. (2) `supervisor.rs` is at `src/collection/window/supervisor.rs` and needs no change, because the handback goes through `controller.finish_close`. (3) Where I touched files outside the block's list: `mod.rs` and `tests.rs` each got one line. The controller writes coverage directly to `<data dir>/hub.sqlite` instead of through `HandbackSource`, which would have meant editing `authority.rs`. If any of that should go another way, say so.
