# Receipt REV-M05-R15 - gap-list row 15, write-back deletion (f19224d)

Frozen at hub `fdf932b` (49 commits after f19224d). Read-only; no code quoted.

## 1. Removed set (git show --stat f19224d: 14 files, 17 insertions, 362 deletions)
- Module deleted: `src/import/teslamate/writeback.rs` (271 lines). Names: `write_back_charge_cost` (pub async fn), `connect_writable` (async fn), `TeslaMateCost`, `ChargeCostWriteBackReceipt`, `TeslaMateWriteBackError`; its unit tests (`cost_parser_matches_teslamate_numeric_14_2` and siblings) went with the file.
- CLI: `WriteBackCommand` enum with `ChargeCost` (`charge-cost`), `Command::WriteBack` in `src/application/main/cli.rs` (31 lines removed); dispatch arms in `src/application/main/dispatch.rs` (38 lines removed); one line in `src/application/main.rs`.
- Wiring: `pub mod writeback` in `src/import/teslamate/mod.rs`, re-export in `src/lib.rs`, one test line in `reader/bounded_tests.rs`.
- Docs: `docs/guides/cli.md` (-1), architecture overview and source-layout, changelog (+2), migration (+11/-). Test-fake renames only: `refresh_tests.rs`, `fake_tesla.rs`.
- Config keys: none beyond the CLI subcommand found in the diff.

## 2. Proofs at fdf932b
P1 Removed names gone. `git grep -nIE 'write_back|WriteBack|writeback|TeslaMateCost|connect_writable|TeslaMateWriteBackError|ChargeCostWriteBackReceipt|write-back' fdf932b -- src docs/guides docs/architecture Cargo.toml macos scripts packaging` = 0 hits. Whole `docs` minus archive = 3 hits, all history: `docs/releases/changelog.md:81`, `:147`, `docs/releases/migration.md:212` (removal notes).
P2 No write SQL on the source. Source connections are tokio-postgres only in `src/import/source_db/reader/connection.rs:214` (NoTls) and `:234` (TLS), used via `direct.rs` and `reader/*`. Write-statement regex (INSERT INTO, UPDATE..SET, DELETE FROM, TRUNCATE, DROP, ALTER TABLE, CREATE TABLE/INDEX/TEMP, COPY..FROM) over `src/import` = 0 hits. Statements sent to the source: `SELECT` projections (`direct.rs:862,1360,1464+`), `COPY (...) TO STDOUT WITH (FORMAT BINARY)` (`reader/credentials.rs` `binary_copy_sql`; `reader/bounded.rs:334` `copy_out`), `SET TRANSACTION SNAPSHOT` (`credentials.rs:266`), `ROLLBACK` (`connection.rs:77`), `SET LOCAL` timeouts (`current_position.rs:50`). `copy_in` calls under src/import: 0. The `.execute(` hits in `src/import` (physical_delta_*, projection_state/store.rs, tests) are rusqlite on Hub-local SQLite, not the source.
P3 Read-only mechanism. `src/import/source_db/schema.rs:54-58` `READ_ONLY_SESSION_SQL`: `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY`, then `BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY`. Applied through `ReadOnlySource::session_sql` (`source.rs:89-90`; assertion at `source.rs:191`) by `reader/schema.rs:3-9` `prepare_read_only_snapshot`, and by `reader/credentials.rs:242-250` for the snapshot-import lanes. A runtime check reads `transaction_read_only` (`reader/diagnostics.rs:478`) and fails when false (`diagnostics.rs:355`). Importer logs the read-only snapshot (`importer.rs:913`). No DB role or GRANT mechanism exists in src/import; enforcement is session/transaction level only (inference: a source role with write rights could still be used, but every statement sent is a read and the transaction is server-enforced read-only).
P4 No re-add. `git log --oneline f19224d..fdf932b -- src/import` = 4 commits (9f5e783 N1 rename teslamate to source_db, 08b06b8, 7b8d5f3, 7ade569). `git log -p` over them, added lines matching write-SQL or `.execute(` = 0 (excluding diff headers). The N1 rename moved the module path `src/import/teslamate` to `src/import/source_db`; P1 and P2 were run on the renamed tree, and `writeback.rs` does not exist there.

## Residue
None on the source-database path. Notes, not residue: the Hub-local `control set-charge-cost` / `ChargeCostMode` feature remains (writes the Hub's own store, never the source; `src/application/main/charge_cost_cli_tests.rs`). Row 15 stays "commit-message proof" plus this receipt; I ran no build or tests.

## Verdict
deletion-complete
