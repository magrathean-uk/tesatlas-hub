## RESULT FIX-B2
status: done
summary: #48, #49 and #81 are each fixed in their own commit, each with a focused test. The lane job on final head 4549b8f3 passed clippy and the four named tests. The layout, provenance and name-policy gates pass. docs/guides/configuration.md (about line 211) does not yet list the new healthy detail code `collector_inventory_unavailable`; it is outside this brief's files, so it is left for the lead.
changes: three fix commits (1e9fc472 #48, cc06195a #49, a71d5f35 #81) plus two test-only commits, d897a6e2 and 4549b8f3. The tests are in tests/retry_pacing.rs and storage/db/tests/collector_state.rs, with the auth_state wire-code list extended. The collector scheduler_state and scheduler_errors files, the account-row migration and readiness.rs were touched. The migration is the schema v82 rung. The merge commit 20425370 and the v81 import feature commit 93e5a3d4 are also on the branch.
verification: lane job fix-b2-5 `cargo clippy --locked --all-targets -- -D warnings` pass. The 4 named tests pass (0 failed). `verify-repository-layout.py`, `verify-provenance.py` and `verify-name-policy.py --strict` all pass on 2527 tracked files. Notes are in `.plan/work/FIX-B2/notes.md`.
risks: none
questions_for_g: none
