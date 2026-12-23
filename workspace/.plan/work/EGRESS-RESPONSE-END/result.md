## RESULT EGRESS-RESPONSE-END
status: done-unverified
summary: Test 8b02cc65 (egress_window_end_a_wall_step_back_after_the_gate_reads_keeps_a_refresh_inside_its_allowance) and fix 36e3fe04 committed: token-exchange permits take the wall deadline from the reading before the gate's, as on a57b78d5; request and stream permits keep round 2's earlier of two readings. Not verified: lane entry check-7 got its slot after 1397 s and timed out at 1500 s during cargo check. Lead to queue /Volumes/4TB/dev/jobs/teslatlas-service/EGRESS-RESPONSE-END-lane6.sh. Notes in .plan/work/EGRESS-RESPONSE-END/notes.md.
changes: src/api/fleet_api/egress.rs, src/api/fleet_api/tests.rs
verification: none completed; not run: cargo check --locked --all-targets, clippy --all-targets -D warnings, egress_window_end_ tests, fleet/credential_sign_in/legacy tests, four gates, red run on 18a4d0cb (all in lane6.sh)
risks: new test sleeps 2 s real time across two periodic re-checks; the backward-then-forward step inside one gate call (P1 edge) remains, accepted to backlog
questions_for_g: none
