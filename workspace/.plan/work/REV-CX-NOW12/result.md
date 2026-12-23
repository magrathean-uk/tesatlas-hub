## RESULT REV-CX-NOW12
status: done
summary: Changes required at `fda2b8cb`. One P1 and four P2 findings recorded.
changes: `.plan/work/REV-CX-NOW12/findings.md`, `.plan/work/REV-CX-NOW12/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check db395b0f...fda2b8cb` passed. Build and test results came from the lead’s lanes.
risks: The frozen tip also retains a v81/v82 preflight mismatch. Main has the separate fix at `eb7d7e4c`.
questions_for_g: none

### Findings

- **P1** `hub/src/storage/setup_marker.rs:297` — Overwriting a markerless signed-in Hub’s catalogue in place with a fresh catalogue preserves the file’s birth time. The timestamp check passes, the original keyring is quarantined, and preflight and Serve admit the replacement as idle.
- **P2** `hub/src/storage/setup_marker.rs:245` — If the installation-ID page is corrupt but SQLite can read the header and schema, the fallback discards the failed read. Serve can switch the catalogue to WAL before it fails on the same damaged page.
- **P2** `hub/src/storage/setup_marker.rs:319` — If directory sync fails after the rename, the error tells the operator to move a source path that has already gone. The next start skips the failed barrier and accepts the move without establishing durability.
- **P2** `hub/src/storage/setup_marker.rs:281` — If launchd’s Serve acquires the lifetime lock first, simultaneous app Start can report catalogue loss while Serve successfully quarantines the orphan and starts idle.
- **P2** `hub/src/storage/setup_marker.rs:237` — Successful orphan recovery writes a warning to stdout before the ready JSON. A caller decoding stdout as one JSON document fails despite the successful exit.
