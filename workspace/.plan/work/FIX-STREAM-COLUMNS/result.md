## RESULT FIX-STREAM-COLUMNS
status: done
summary: The four collector_resilience "readiness dropped" failures do not come from this branch. The run-job TMPDIR makes the control-socket path about 115 bytes, over the macOS 104-byte limit, so the collector stops with ResidentControlSocket. On this branch all 22 pass with a short TMPDIR. No product or test change for that; lanes running collector tests need a short TMPDIR or job folder name.
Also fixed: the duplicate-frame check (session.rs same_sample) ignored est_heading, so a frame changed only in est_heading was dropped as a duplicate; new test fix_stream_columns_a_changed_est_heading_is_not_a_duplicate. Commit 0871b95e.
Docs: no prose under docs/ (hub or workspace) describes the stream columns, R15 or est_heading; code comments were already current; nothing changed.
Details: ~/dev/source/teslatlas-service/.plan/work/FIX-STREAM-COLUMNS/notes.md, section Round 3.
changes: src/collection/tesla_stream/session.rs, src/collection/tesla_stream/tests.rs
verification: diag-r3a (run-job TMPDIR, cargo test --lib -- collector_resilience): 4 failed, reproduced; diag-r3c (TMPDIR=/private/tmp/fsc3): 22 passed; lane check-r3 on 0871b95e with short TMPDIR: cargo check --locked --all-targets pass, cargo test --locked --lib -- collector_resilience tesla_stream 218 passed 0 failed
risks: lanes started by run-job with a deep job folder will keep failing the socket-binding collector tests until TMPDIR is shortened; clippy, the gates and the wider suite not run (left to the lead per rule 13)
questions_for_g: none
