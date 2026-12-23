## RESULT TM450-PIN
status: done
summary: Step 1 was already committed in round 1 (c4fd61c2, f5dc5e6b), so this round checked it and finished it. The Hub's own hashing over the 108-migration list file gives 65c5af75...b3da, which matches the pinned hash. MIN_SUPPORTED_MIGRATION and MAX_VALIDATED_MIGRATION are both 20261102130000, and a 4.4.0 source is refused as legacy with the upgrade wording.
  Commit c67cbc06 adds a test that pins the hash literal and a test showing terrain_elevation_queue is never read and does not trip the probe. The probe only lists its own 11 tables by name.
  Live co-check on pg18-20261119: source-check exit 0, compatible, v4_5_compatible_schema, 108 migrations, newest 20261102130000. The full history import into a new scratch Hub data folder exited 0 in 678 s, status imported, <row-counts> projected rows. The cluster was stopped afterwards.
  The first import attempt was refused before reading anything because my scratch config left the collector on. It passed once the collector and Legacy auth were turned off in the config. Full counts are in .plan/work/TM450-PIN/notes.md (Round 2).
changes: src/import/source_db/schema/tests.rs (c67cbc06); earlier in this branch: c4fd61c2 (schema.rs, CLI text, docs/releases), f5dc5e6b (App and Localizable.strings)
verification: all through day lane tesatlas-TM450-PIN on c67cbc06. cargo check --all-targets pass; focused lib tests (source_db::, updates_delivery, operator::cli) 397 passed, 9 ignored; focused bin tests (source_check, migration) 21 passed; clippy -D warnings pass; release build pass; AppKit focused tests 488 passed, 0 failed; four gates pass; live source-check pass; live history import pass
risks: The import was history-only. Serving the Hub, App pairing and sync were not exercised, and the one waiting history publication is only released when the Hub next serves. | Round 1 note still stands: if the 4.5.0 elevation backfill changes a lot of history, one vehicle's later imports can be refused over and over | Unfiltered full suite not run (the nightly run by the lead covers it)
questions_for_g: none
### Findings
Source (counts only): <row-counts>
Import report: <row-counts>
Hub store: <row-counts>
Binary: release build from c67cbc06, copied outside the repo, sha256 f2596457...0a10; installed Hub and its data not touched
