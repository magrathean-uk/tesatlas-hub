## RESULT M07-T05
status: done
summary: Restored blocked-rotation 404 at src/sync/prepared_map.rs:1209.
Invalidation points: admission :1164, generation :1203, receipt head :1244, pack head :1265.
journey6_invalidation covers correction, deletion, apply-before-match, blocked receipt/pack 404 on both served profiles, and both synthetic generation scenarios.
Documented the defensive generation guard and existing regression test; verified item 13’s references remain :851.
changes: src/sync/prepared_map.rs; src/sync/prepared_map/journey6_invalidation.rs; docs/development/v7/live-sync-wire.md
verification: PASS: git diff --check, rustfmt --check, repository layout, provenance and strict name-policy gates. Cargo not run as instructed. clean-development doctor FAILED: dead/unverifiable lifecycle-lock owner; no repair attempted.
risks: Final compilation and journey6_invalidation execution remain with the coordinator; generation and apply-order cases use synthetic reference fixtures.
questions_for_g: none
dispatch: committed 7ef26be on task/M07-T05-prepared-invalidation (3 paths: docs/development/v7/live-sync-wire.md, src/sync/prepared_map.rs, src/sync/prepared_map/journey6_invalidation.rs)
