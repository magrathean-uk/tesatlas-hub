## RESULT FIX-UPGRADE-RO
status: done
summary: A set-up Hub at schema 78 to 82 now passes check_catalogue and check_unmarked_catalogue, then migrates to head 83 with its installation id unchanged. The checks open the catalogue through a new migration-candidate read-only opener, and the other read-only routes keep their set. Not run on fca169df; the 82 failure there is asserted in a store_opening test, not executed.
changes: src/storage/db/store_opening.rs, src/storage/setup_marker.rs, src/storage/db/tests.rs, src/storage/db/tests/upgrade_start_checks.rs (new); notes at .plan/work/FIX-UPGRADE-RO/notes.md
verification: lane entry FIX-UPGRADE-RO-check-2 on 6e81ab76: check --all-targets pass, clippy -D warnings pass, tests setup_marker 2, fresh_install_journey 6, store_opening 1, migration 98, all pass; layout, provenance, own-code and name-policy gates pass
risks: macos_launch_agent.rs:109 and start_preflight.rs:100 still use open_read_only, so the app's Start preflight and a marker-less never-configured Hub at an older schema can still refuse, outside brief scope; v79 to v82 tests use head catalogues rewound to the older version, v78 uses the real floor fixture
questions_for_g: none
