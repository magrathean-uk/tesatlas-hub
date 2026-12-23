## RESULT COLLECT-GATE
status: partial
summary: Fixed both test compile errors in commit f2ab878f, with no production change. write_guard.rs unwraps the replay's new Option result. fix_round_c3.rs uses Box::pin, so the tick's borrow of the bed ends after the await. Check and clippy pass. Cause of partial (done-unverified): check-3 was killed (143) while building the tests when the session wrapper hit its limit, and check-4 got no slot in 1500 s (timeout 124), so the test filters and the red proof did not run. The command for the lead is in notes.md under Round 3 (scripts round3.sh and red3.sh).
changes: src/collection/collector/tests/write_guard.rs, src/collection/collector/tests/fix_round_c3.rs
verification: lane check-3 on f2ab878f: cargo check --locked --all-targets pass, clippy --all-targets -D warnings pass; repository gates layout, provenance, own-code and name-policy --strict pass; not run: collect_gate_ c9_ live_delta_ handback tick intake_latency p3bf2 fleet_loop r56g filters and the red proof on 20c9b95b
risks: round-2 runtime behaviour (the r56g replay retry, the loop test's 30 s wait) is still unverified; red3.sh also reverses write_guard.rs because the old replay returned Result<usize>
questions_for_g: none
