## RESULT M02-T10
status: done
summary: All eight round-2 findings fixed and committed one by one (bd9bc9f to fe48b2c), plus two follow-ups. 96ff939 fixes a real bug the impostor test found: Tokio refused a blocking socket during the peer check. aa7c2c8 fixes two defects in my own tests. Every finding has a test that plays the reviewer's scenario. Owner-authorised bootstrap is a macOS dialog in G's session. Signed rotations use the pinned issuer key. Details and the commit-per-finding table are in /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T10/notes.md.
changes: src/runtime/operator.rs, src/runtime/operator/{admission,authority,channel,issuer,tests,trust(new)}.rs, src/application/main/{dispatch,macos_service,credential_sign_in_tests,operator_window_tests(new)}.rs, tests/cli_admission.rs; outside the block's files: list, the brief's finding 1 required src/platform/hub_user_process.rs and src/storage/db/credential_pairs.rs
verification: hub@aa7c2c8, G's Mac, umask 022, HEAVY_BUILD_SLOT=hub, 3 test threads, under run-job (/Volumes/4TB/dev/jobs/hub-M02-T10-verify3): cargo test --locked --test cli_admission PASS 7/7; cargo test --locked --lib collection_window PASS 48/48; cargo test --locked --bin teslatlas-hub PASS 130 (2 ignored). Earlier runs on intermediate commits failed and led to 96ff939 and aa7c2c8. cargo check --locked --tests passed after each finding. No job is left running.
risks: The bootstrap dialog (osascript) has no automated test in the logged-in LaunchAgent session; a Mac without a GUI session refuses bootstrap and rotations must be endorsed. The service is authenticated by its executable (from ps) plus its peer uid and pid, so an app shipping a different Hub build is refused service_unauthenticated. Finding 1 changes production behaviour outside the block's files: the vault admission and credential connection are now released on close (two at once are still refused).
questions_for_g: none
### Findings
1. Two windows in one service lifetime: bin operator_window::collection_window_two_windows_in_one_service_lifetime_both_open_the_vault (production library flags).
2. Recovery state: lib collection_window_operator_recovery_state_restores_keys_before_any_is_created.
3. Trust: lib collection_window_operator_trust_needs_the_owner_or_the_pinned_issuer.
4. Admission race and first use: lib collection_window_operator_import_admission_locks_before_it_reads_the_state.
5. Observation supervision: lib collection_window_operator_observation_is_supervised_for_its_whole_life.
6. Deadline, shutdown and paths: lib collection_window_operator_channel_has_a_deadline_and_stops_promptly.
7. Impostor listener: cli_admission collection_window_an_impostor_on_the_socket_receives_nothing.
8. Absent or other configuration: lib collection_window_operator_restore_admission_follows_the_host_claim, plus the absent-configuration case in cli_admission authority::collection_window_import_and_restore_wait_for_the_window_to_close.
