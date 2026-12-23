## RESULT M04-T02
status: done
summary: Added `tests/delivery_restart.rs` with 7 journey 2 tests plus a child-process helper. All pass, 8 passed and 0 ignored, and 3 further runs were stable. They cover interrupt before commit, interrupt after commit before acknowledgement, collector and Hub restart, network loss, and a storage limit reached. Each uses SIGKILL of a child process or a real file-size limit, not mocks. No product gap showed up, so no case carries an M04-T01 ignore. Nothing is committed.
changes: `tests/delivery_restart.rs` (new, untracked; no fixtures needed, data is synthetic in code); notes in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T02/notes.md`
verification:
- `cargo test --locked --test delivery_restart -- --test-threads=3`: pass, under the hub slot, nice 12, `CARGO_BUILD_JOBS=3`, after waiting out several exit-75 retries.
- `cargo clippy --locked --test delivery_restart -- -D warnings`: fail, on 35 existing errors in lib code from the M01 admission, none in my file. My test compiled with no warnings.
- `python3 scripts/verify-repository-layout.py`: fail, on `src/test_unavailable_fixture.rs` (already known, M01-T13). The provenance and name-policy gates were not run.
risks:
- The collector's HTTP side cannot be reached from an integration test: the fake Tesla and the `VehicleData` constructors are crate-private. The tests drive `accept_owner_observation_and_lifecycle` (the tick's transaction) instead, and network loss is modelled as no delivery, nothing moves, then resume without loss or duplicate. A test through the real collector would need those exposed.
- In one run `append_observation` returned an error under the file-size limit although its commit was durable (45 rows for 44 acknowledged). The retry is idempotent, so no loss or duplicate. The test accepts either outcome and asserts one row after retry. The limit is `RLIMIT_FSIZE`, so the error is an I/O write error, not `SQLITE_FULL`.
- The new file needs a `provenance-manifest.json` classification when staged (outside this block's files), and the storage-limit test hard-fails if the limit is never reached.
questions_for_g: none

### Findings
Tests per acceptance line, all in `tests/delivery_restart.rs`:
- Interrupt before commit:
  - `interrupt_before_commit_loses_nothing_committed_and_the_retry_gives_one_result`: a child writes a large uncommitted transaction and is SIGKILLed. After restart none of it survives, the earlier commit is intact, and the retry matches an uninterrupted run.
- Interrupt after commit, before acknowledgement:
  - `interrupt_after_commit_before_acknowledgement_gives_one_logical_result_on_retry`: the child commits the whole drive and is killed before acknowledging. The retry returns `inserted == false` for each delivery, with no second drive and no new rows, and the durable state is identical.
  - `a_retry_in_the_same_process_is_one_logical_result_too`: the same check without a crash.
- Collector and Hub restart:
  - `collector_restart_mid_drive_with_an_overlapping_replay_matches_an_uninterrupted_run`: identities are stable and an overlap replay is a no-op.
  - `hub_killed_mid_drive_resumes_from_its_durable_state`: a SIGKILL mid-drive, then the drive completes identically to a clean run.
- Network loss:
  - `network_loss_writes_nothing_and_collection_resumes_without_a_duplicate_or_a_loss`.
- Storage limit with an honest failure:
  - `storage_limit_reached_fails_honestly_keeps_every_acknowledged_commit_and_recovers`: a child under a hard file-size limit. The failure is reported as an error naming a storage problem, every acknowledged commit stays durable, and after recovery the retry leaves exactly one row.
