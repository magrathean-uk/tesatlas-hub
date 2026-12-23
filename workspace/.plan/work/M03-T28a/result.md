## RESULT M03-T28a
status: done
summary:
- Monthly repair scheduler added in the serving process, with a per-vehicle record under `drive_repair_schedule:<vehicle>`.
- It covers every rule in the brief: first run after the first completed import, 30-day interval, one catch-up after a wake or forward jump, a backward-jump guard, and deferral for an import, hand-back, backup or open window.
- Backoff is 1 h, 6 h, then daily; a no-change pass writes only last and next run and publishes nothing.
- Automatic runs are off until a stored `automatic = true`; while off, a tick only reads the record.
- It starts beside the backup schedule in `dispatch.rs` and stops on every stop path.
changes:
- `src/runtime/broken_drive_repair.rs` (new)
- `src/runtime/broken_drive_repair/tests.rs` (new)
- `src/runtime/mod.rs`
- `src/storage/db/drive_repair.rs`
- `src/application/main/dispatch.rs`
- `src/application/main/backup.rs`
- Not in the listed scope: `src/application/main/backup.rs`. I put the `start_repair_schedule` helper there, beside `start_backup_schedule`.
verification:
- `cargo check --locked --all-targets` is clean.
- Clippy `--all-targets -- -D warnings` is clean.
- `broken_drive_repair_schedule_`: 16 passed.
- `broken_drive_repair_`: 65 passed.
- `backup_schedule`: 38 passed.
- `handback`: 58 passed.
- `service_cli`: 4 passed, in the binary's tests (`--bin tesatlas-hub`), not `--lib`.
- The layout, provenance, own-code and name-policy gates pass.
risks:
- Each scheduled pass writes one plan batch row through the existing `plan_drive_repairs`, even when nothing changes.
- A window can open while a pass is running. The publication gate still guards the head publish.
- A Hub restored without its cursor key defers every pass rather than failing.
questions_for_g: none
