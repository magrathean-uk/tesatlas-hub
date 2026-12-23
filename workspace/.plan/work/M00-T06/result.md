## RESULT M00-T06
status: done
summary: DEC-006 is fixed. `zip` goes from 8.6.0 to 9.4.2, the latest 9.x on crates.io, with the same `deflate` feature set. `Cargo.lock` also gained `constant_time_eq` 0.6.1 and `nix` 0.31.3 as zip 9 transitive dependencies, and `typed-path` moved to 0.13.0. Nothing in `terrain_cache.rs`, its tests or `write_guard.rs` changed, because `ZipArchive`, `ZipWriter` and `SimpleFileOptions` compile and pass as they were. The criterion is met: the audit script runs and passes, so no high or critical advisory remains.
changes: Cargo.toml, Cargo.lock (commit c419447 on task/M00-T06-dep-audit)
verification:
- `cargo check --locked --all-targets -j3` under the heavy-build lock: pass
- `cargo test --locked --lib terrain_cache`: pass, 79 passed
- `cargo test --locked --lib write_guard`: pass, 2 passed
- `scripts/audit-dependencies.sh`: pass ("dependency audit passed", provenance 1687 files)
- `git status --porcelain`: empty
risks:
- I ran cargo directly with the routed environment, nice 12, `-j3` and 3 test threads, under `with-heavy-build-lock.sh`. `scripts/dev/run-worktree.sh` refuses this worktree, which is under `worktrees/hub/` rather than `worktrees/teslatlas-hub/`.
- Tests ran only for the zip-using modules (terrain_cache and write_guard), not the full suite, which belongs to the night window.
- `cargo update -p zip --precise 9.4.2` ran outside the lock because it compiles nothing.
questions_for_g: none
