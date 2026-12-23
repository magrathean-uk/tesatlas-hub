## RESULT ISS-A3851
status: done-unverified
summary: F1, F2 and F3 are fixed with one commit each on task/ISS-A3851-a3851 (678ee443, bc813bc2, 7fee17fd). #51 is unchanged.
F1: the final checkpoint now runs on its own thread and is waited for only within the remaining budget; a slow one is reported as not completed and the WAL stays for the next start.
F2: once a stop is accepted, operator requests (window status excepted) are refused with service_stopping and the window supervisor stops its collector straight away.
F3: a collector still running after its allowance now fails the stop as a "collector" timeout instead of a clean stop.
Not compiled or tested yet: the run (job ISS-A3851-r2) never got a heavy-build slot and was stopped.
changes: src/application/main/source_check.rs, src/application/main/dispatch.rs, src/runtime/operator/authority.rs, src/runtime/operator/tests.rs; notes.md (Round 2), hub/.plan/work/ISS-A3851/lane-r2.sh, progress.md
verification: layout, provenance and name-policy gates pass (rc=0, run outside the slot); cargo check --all-targets, the new focused tests and the fail-before runs were not run (no slot). Lead runs hub/.plan/work/ISS-A3851/lane-r2.sh, which re-breaks each fix one at a time with sed to show its test fails, then restores the file with git checkout.
risks: A checkpoint cut off at the deadline is left running on its thread until the process exits; SQLite keeps the WAL, but the exit time on a slow filesystem is still unmeasured.
The App gets a new refusal code, service_stopping, during the drain; it is not mapped in the App yet.
The early supervisor stop takes the collector's allowance when the stop is accepted, so the later stop_within resend is ignored by design.
questions_for_g: none
