## RESULT M08-T22
status: done
summary: Final commit 522d000c (main merged cleanly at d1c00010, then 5608f519 and 522d000c). The runtime inventory now runs on a blocking task only after the operator channel is bound and the listener is open, with the same log line. A test shows the hook runs only once the listener accepts connections. It needs a loopback listener; the order inside the real Serve start cannot be observed without running Serve, so it rests on the code order. The admission's doc comments and notes now say it reads rows that grow with the number of cars, not with history or packs. The table of work still done before the listener is in .plan/work/M08-T22/notes.md (round-2 section).
changes: src/api/server.rs, src/api/server/summary_clock.rs, src/api/server/tests/b3_c6_s1.rs, src/api/server/tests/loopback_access.rs, src/application/main/dispatch.rs, src/platform/macos_launch_agent.rs, src/platform/macos_launch_agent/tests.rs; notes.md and progress.md in .plan/work/M08-T22/
verification: all at 522d000c in the day lane. cargo check --locked --all-targets pass. cargo test --locked --lib: macos_launch_agent 65 passed, preflight 11 passed, serve_runs_its_listening_hook_only_once_the_listener_accepts 1 passed, fx1_ 4 passed, production_start_admission 3 passed, 0 failed. cargo clippy --locked --all-targets -- -D warnings pass. Layout, provenance and strict name-policy gates pass.
risks: No inventory line is logged when a start stops in the recovery-pending wait or when the Fleet command proxy fails before Serve. The doc comment of log_runtime_inventory (src/runtime/diagnostics.rs) still calls it cheap; I left it because the brief did not name that file.
questions_for_g: none

### Findings
What still runs before the listener (checked at 522d000c, nothing changed), with what each one's cost is bound to:
- WAL checkpoint: the outstanding write-ahead log
- Pack staging sweep, import spool recovery, clearing import_generations: leftovers of interrupted work
- Admission reads (readiness counts, configured-car join, Owner format and presence rows): number of cars
- Missing setup marker; identity tidy without its marker: number of cars, only in those states
- collector_can_start credential status (opaque fences, refresh ancestry, old history): length of the credential history
- Legacy V2 base-binding recovery: one pack, only for a base without a binding
- v78/v79 migration count: first open after an older schema
- No longer before the listener: the runtime inventory (observation and pack-reference counts)
