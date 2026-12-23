## RESULT M07-T05
status: done
summary: Prepared results now reject stale restore generations, including pinned lineage bindings; served contracts unchanged.
Invalidation points: src/sync/prepared_map.rs:1159, :1189, :1213, :1256, :1273, :1299.
journey6_invalidation covers correction, deletion, apply-before-match on both profiles, restore-generation changes and pinned bindings.
Fixed both item 13 citations to hub_sync_v1.rs:851.
changes: src/sync/prepared_map.rs; src/sync/prepared_map/journey6_invalidation.rs; docs/development/v7/live-sync-wire.md
verification: PASS rustfmt --check --edition 2024 on changed Rust files; PASS git diff --check.
PASS python3 scripts/verify-repository-layout.py and verify-provenance.py with the final candidate manifest.
PASS earlier tracked-file strict name-policy check; FAIL candidate rerun launch because run-job requires sandbox-denied ps.
risks: Cargo compilation and cargo test --locked --lib journey6_invalidation remain for merge, as instructed; candidate name-policy rerun pending; reference-consumer tests do not prove App runtime behaviour.
questions_for_g: none
dispatch: committed eb3eb73 on task/M07-T05-prepared-invalidation (3 paths: docs/development/v7/live-sync-wire.md, src/sync/prepared_map.rs, src/sync/prepared_map/journey6_invalidation.rs)
