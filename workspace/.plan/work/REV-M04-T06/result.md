## RESULT REV-M04-T06
status: done
summary: verdict: approve
reviewed: 59f59f7
Reviewer: I am Opus on a different Claude account from the author, not the other vendor, because Codex is out of capacity until 14 November. I reviewed both stacked tasks, M04-T06 and M04-T07. Nothing blocks.
The removal can never delete a pack that a catalogue row, a retired lineage, a concurrent publication or startup repair still needs. Every removal holds the publication gate. The original error is always the one returned. Making `publish_v2_delta` test-only leaves no production caller without the gate. The tests reach the failure after the pack write. Rule 1: no copied code and no attribution marker. Details are in .plan/work/REV-M04-T06/findings.md.
changes: .plan/work/REV-M04-T06/findings.md, .plan/work/REV-M04-T06/progress.md
verification: none run (reading only, no builds)
risks: the brief's verify ran only `cargo check --tests`; the non-test `cargo check --locked` and clippy have not run since `publish_v2_delta` became `#[cfg(test)]`; the write_guard tests whose call sites changed have not run
questions_for_g: none
### Findings
1. Non-blocking: src/collection/collector/owner_supervision.rs:1985, 2059, 2088. The publication gate is optional, and with no gate the cleanup is silently skipped. Only test code passes no gate today. Fix (hardening): make the gate a required parameter, and have the test wrappers and write_guard.rs:952 acquire one with `try_acquire_publication_gate()`.
2. Non-blocking: src/collection/collector/tests/orphan_pack.rs:84-101. The check that no file remains would also pass if the failure came before the pack write. Today the asserted error text pins the failure after the write, so the test is valid. Fix: also assert that a pack was written before the fault.
3. Non-blocking: src/collection/collector/tests/write_guard.rs:589-603, 691-700, 966. The finalize and commit trips now go through the removal, which the guard refuses. These tests compare only the database, so the only proof that the pack file survives is the unit test at orphan_pack.rs:206. Fix: assert that the pack file still exists in those cases.
4. Non-blocking, outside the block's scope and older than this change: collector.rs:195, projection.rs:992, owner_supervision.rs:1912. If releasing the sync claim fails after a failed publication, that error replaces the original one. It is not the removal's doing; record it in the backlog only if wanted.
5. Note: the T06 author's answer checks out. Backups copy only packs a catalogue row references (storage/db/maintenance.rs:534, 662), and sync serves packs only through catalogue rows. Old orphans therefore cost disk space only, and the block's premise that backups archive the whole directory is out of date. A start-up sweep is optional; it would have to hold the gate and skip files that repair owns.
Batch suite must cover:
- `cargo check --locked` (non-test build) and clippy
- `cargo test --locked --lib orphan_pack` (8 tests)
- the write_guard tests, especially the p3bf2 publication, delta, export-replay and export_compaction cases
- the projection_and_outbox, loop_drain and publication-turn tests
- the importer tests that share `remove_unretained_pack`
