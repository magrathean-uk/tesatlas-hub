## RESULT M08-T31
status: done
summary: An unchanged updates-only capture is now answered from its content and full source binding against the stored signed no-op, with no pack rebuild, so a new SQLite or zstd version writes no replacement pack. A legacy catalogued pack is read in full and checked against its digest before any byte is sent, range requests included; damage gives 503. Committed as hub@0ff73aef. Notes at .plan/work/M08-T31/notes.md.
changes: src/sync/updates_delivery.rs, src/sync/updates_delivery/tests.rs, src/api/server.rs, src/api/server/tests/catalogue.rs, src/api/server/tests/server_limits.rs
verification: day lane on 0ff73aef: cargo check pass; cargo clippy --all-targets -D warnings pass; cargo test --lib updates_delivery plus 15 pack-serving tests by name: 28 passed, 0 failed. Gates pass: layout, provenance, own-code (0 hits), name policy --strict (0 errors).
risks: The legacy-pack check holds the whole pack in memory, worst case 8 x 64 MiB (typical packs 8-16 MiB); The no-op path no longer re-reads the stored pack, which is now checked when it is served and by doctor or backup; No whole-suite run yet (lead's night run)
questions_for_g: none
