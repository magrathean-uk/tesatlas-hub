# Features, compared with the recorder

This page lists what the Hub does today for a household on Linux that uses the
legacy Tesla login, beside what the existing recorder does for its owner. "The
recorder" is the program that [Getting started](../guides/getting-started.md)
imports from. Its side comes from its public documentation, read on 1 January
2027, and from measured behaviour. The Hub's side is `main` at commit `5f715d88`
of 30 December 2026. [Status](status.md) draws the conclusion, and the
[plan](plan.md) orders the work.

- **Working**: the shipped program does it and the named test proves it, with
  synthetic cars and stand-ins for Tesla. It does not mean that a real car has
  confirmed it.
- **Partial**: the last column says what is missing.
- **Missing**: no code. **Retired**: removed on purpose.

Code paths are below `src/`. Tests marked **PG** need a PostgreSQL server and are
skipped by a plain `cargo test`. Every named test passed on Linux on 30 December
2026 or on a Mac on 1 January 2027; [Status](status.md#tests-behind-this-page) has
the runs.

## Sign-in

| Feature | State | Code | Test | Missing |
| --- | --- | --- | --- | --- |
| Sign in with Tesla on a server without a screen | Working | `auth/credential_sign_in/owner_session.rs` | `owner_sign_in_on_a_signed_out_always_on_hub_starts_collection` | The owner copies an address out of the browser, if needed from its developer tools |
| Renew the login before it expires and after a 401 | Working | `auth/legacy_auth/schedule.rs`, `auth/credentials.rs` | `c5t07_a_cars_401_confirmed_by_a_401_is_counted_forces_one_refresh_and_is_sent_once_more` | |
| Never send a token again that may be spent | Working | `auth/legacy_auth/attempt.rs` | `t48_a_request_that_is_never_answered_leaves_the_outcome_unknown_for_good` | A lost answer costs a new sign-in |
| Take over the recorder's stored login | Working | `application/main/source_takeover.rs` | `source_token_row_reads_single_pair_and_rolls_back_before_returning`, `journey_b_the_switch_takes_the_login_over` (PG) | The journey replaces the token read with a double. Documented for Debian only |
| Paste ready-made tokens, as the recorder allows | Retired | `application/main/source_takeover.rs` | `source_takeover_input_refuses_token_keys_as_source_credentials` | Use the browser sign-in or the take-over |
| First sign-in at Tesla's China service | Missing | `auth/credential_sign_in/owner_client.rs` | | A stored China login is renewed |
| More than one Tesla account | Missing | | | One account, with several cars |

## Recording

| Feature | State | Code | Test | Missing |
| --- | --- | --- | --- | --- |
| Record all the time on Debian | Working | `runtime/operator/authority.rs` | `owner_sign_in_on_a_signed_out_always_on_hub_starts_collection` | The test runs the program; the [package proof](package-proof.md) ran the installed service |
| Record all the time in Docker | Missing | `runtime/operator/authority.rs`, `Dockerfile` | `h5_always_on_starts_only_with_the_account_home` proves the refusal | The image has no account entry that the Hub accepts |
| Drives: start, end, distance, route | Working | `runtime/lifecycle/drive_and_charge.rs` | `a_restart_mid_drive_gives_the_rows_of_an_uninterrupted_projection` | |
| Live stream during a drive, with reconnect | Working | `collection/tesla_stream/session.rs` | `collector_m04_t12_outage_fast_phase_then_slow_phase_and_recovery` | No notice when another program takes the stream |
| Charges: energy, power, phases, curve | Working | `runtime/lifecycle/drive_and_charge.rs` | `st57_an_offline_garage_charge_continues_across_the_gap` | |
| Let the car sleep, never wake it | Working | `collection/collector/scheduler.rs`, `collection/collector/scheduler_sleep.rs` | `ct21_sleep_eligibility_follows_the_use_table`, `ct33_the_canonical_scenario_with_a_restart_never_wakes_the_car` | |
| Settings for each car: streaming, sleep times, locked, free charging | Working | `application/main/control.rs` | `control_settings_disconnect_streams_and_drop_unconfigured_cars` | The LFP setting is stored and changes nothing |
| Online, asleep and offline periods | Working | `runtime/lifecycle/state_and_updates.rs` | `st10_state_intervals_open_close_and_continue` | |
| Software updates of the car | Working | `runtime/lifecycle/state_and_updates.rs` | `st16_update_finish_records_one_row_from_the_install_start` | |
| Efficiency | Working | `runtime/lifecycle/drive_and_charge.rs` | `the_window_edge_is_ninety_per_cent_inclusive` | Needs suitable charges first, as in the recorder |
| Outages, rate limits and restarts | Working | `collection/collector/scheduler_errors.rs` | `ct60_two_hours_of_network_loss_pauses_no_car_and_records_one_gap` | |
| Show when nothing was recorded | Partial | `storage/db/collector_state.rs` | `ct60_two_hours_of_network_loss_pauses_no_car_and_records_one_gap` | Gaps are stored, but no command or route lists them |
| Pick up a car that joins the account later | Missing | `collection/collector/fleet_supervision.rs` | | The owner signs in again and selects it. The recorder reloads the list at a click |
| Say that recording has stopped | Partial | `runtime/recording_check.rs` | `recording_check_tells_an_asleep_car_from_a_stopped_recorder` | The package has a timer, off until the owner sets the address of a monitor. The monitor is the owner's |

## Places and cost

| Feature | State | Code | Test | Missing |
| --- | --- | --- | --- | --- |
| Addresses for recorded drives and charges | Partial | `geo/geocoder.rs`, `collection/collector/streaming.rs` | `c7_t72_jobs_pending` (jobs wait while the service pauses) | Off until the owner names a service, which then receives the positions |
| Elevation | Working | `collection/collector/terrain_worker.rs` | `c9_st28_car_drive` | Off by default |
| Geofences with a tariff | Working | `storage/db/geofence_storage.rs` | `c8_t34_control_end_to_end` | Command line only. One set for each car |
| Cost of a charge, calculated or typed in | Working | `application/main/control.rs` | `t30_the_cost_table`, `t37_total_mode_prints_the_updated_row_and_keeps_the_copy` | Command line only |
| Correct or delete a drive or a charge | Missing | `runtime/operator/cli.rs` | | |

## History, backup and upgrade

| Feature | State | Code | Test | Missing |
| --- | --- | --- | --- | --- |
| Import one car's history, without changing the source | Working | `import/source_db/` | `stateful_direct_capture_publishes_base_skips_unchanged_then_publishes_changed_successor_across_restart` | Reads release 4.6.0 only. A newer schema is refused until the code knows it |
| Repeat or interrupt an import without loss or duplicates | Working | `import/source_db/importer.rs` | `design_later_60_interruption_before_the_commit_drops_the_capture_and_keeps_the_head` | |
| Follow the recorder while it records | Partial | `runtime/history_refresh.rs`, `runtime/history_rebuild.rs` | `a_drive_left_open_for_weeks_neither_blocks_the_head_nor_folds` (PG) | Follows one car: the one imported last |
| Positions of imported drives in the API and the export | Partial | `import/source_db/importer/route_backfill.rs` | `a_backfill_brings_routes_beside_the_seam`, `history_export_does_not_hold_an_imported_drive_without_a_route` | Copied in the background, and never once the Hub records. `status` counts those that wait |
| Keep imported and recorded drives in one history | Working | `storage/db/import_seam_ahead.rs` | `always_on_a_day_of_collection_reaches_clients_without_losing_a_row`, `a_recording_store_refuses_every_import_entry` | Proven for one car |
| Switch with several cars | Missing | | | Neither described nor tested |
| Import from other loggers' files | Missing | | | The recorder imports one other logger's CSV files |
| Write back to the recorder | Missing | | | By design the Hub never writes there |
| Encrypted backup by command | Working | `storage/data_recovery/encrypted_backup.rs` | `backup_encrypted_by_default_verifies_and_restores_through_the_shipped_commands` | |
| Scheduled backup | Partial | `runtime/backup_schedule.rs` | `backup_schedule_real_runner_writes_a_verifiable_generation_and_leaks_no_password` | Off by default. A failure appears in the log, in `backup-status` and in `recording-check` |
| Restore on a new machine | Working | `storage/data_recovery.rs` | `backup_secret_exclusion_restore_requires_a_fresh_hub_login_and_a_new_virtual_key` | By design, sign in and pair again. The clean-host guide covers a mirroring Hub only |
| Upgrade of the data, forward only | Working | `storage/db/migrations.rs` | `import_state_compaction_resumes_after_an_interruption_at_each_step`, `m1_t8_older_schema_ceiling_refuses_baseline_store` | Going back needs the backup made before the upgrade |
| Integrity check and repair | Working | `runtime/diagnostics.rs` | `doctor_judges_a_refusal_and_an_abandoned_session_by_what_came_after` | On request only |
| Take the history out as CSV and GPX | Working | `application/main/history_export.rs` | `history_export_writes_every_row_of_the_car_and_period_as_stored` | Car states and updates are not in it |

## Seeing and using the data

| What the recorder gives | State | Code | Test | In the Hub |
| --- | --- | --- | --- | --- |
| Web page with live status and settings | Missing | | | Not planned. Commands on the server |
| Grafana dashboards: drives, charges, battery health, range, vampire drain, statistics and more | Missing | | | Not planned. No statistics in the API and no supported way to query the database |
| MQTT, the recorder's only supported interface | Missing | | | Not planned. Home automations that read it stop |
| Home Assistant | Retired | | | The package was removed on 29 December 2026. The HTTP API stays |
| No public API | Working | `api/server.rs` | `page_routes_walk_three_pages_with_keyset_continuity`, `route_docs_match_the_served_routes` | The Hub has a documented, read-only [HTTP API](../guides/api.md): current state, closed drives and charges, positions and samples |
| No phone app of its own | Working | `application/main/pairing.rs`, `sync/` | `always_on_seal_brings_a_collected_drive_to_1_4_clients`, `a_wait_wakes_under_a_second_after_a_publication` | Signed sync for the separate Tesatlas App. This repository cannot prove the App |
| TypeScript client | Partial | `sdk-typescript/` | `sdk-typescript/` has its own tests | Unpublished. Reads the current state and drives, not charges |

## Installation and care

| Feature | State | Code | Test | Missing |
| --- | --- | --- | --- | --- |
| Debian package, amd64 and arm64 | Partial | `scripts/build-deb.sh`, `packaging/linux/` | `scripts/test-linux-packaging.sh` | Build it yourself: no package is offered for download |
| Docker image | Partial | `Dockerfile`, `compose.yaml` | `scripts/test-docker-packaging.sh` | Mirroring only, built from source |
| Mirror first, then switch, and the way back | Working | [Switch guide](../operations/switch-to-recording.md) | `journey_b_the_switched_hub_records_the_next_drive` (PG), `journey_c_the_way_back_loses_no_drive` (PG) | The take-over refuses while imported drives wait for their route |
| News about a new version | Missing | | | Check the repository by hand |
| Native Mac app | Retired | | | A Mac runs the Hub in Docker, for mirroring |
| Vehicle commands | Retired | `runtime/operator/cli.rs` | `w03_legacy_cli_refuses_every_action_without_accessing_the_catalogue` | The Hub only reads |
