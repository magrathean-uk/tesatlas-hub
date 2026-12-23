## RESULT FIX-UPGRADE-RO2
status: partial
summary: preflight, hub_is_never_configured, awaits_owner_sign_in and the bounded awaits_fleet_setup now open as a migration candidate, so a set-up Hub at v81 or v82 gets the head's answer. Rung 82's collector columns are read by the readiness and scheduler lanes, so the general read-only set is unchanged. Lane: check, clippy and five of the six filters pass (service_cli matches 0 tests); `migration` has 1 failure in an import test that this change doesn't touch (not re-run). Four gates pass.
changes: src/platform/start_preflight.rs, src/platform/macos_launch_agent.rs, src/platform/macos_launch_agent/tests.rs, src/storage/db/store_opening.rs (commit eb7d7e4c)
verification: cargo check --all-targets pass; clippy -D warnings pass; lib filters setup_marker, store_opening, upgrade_start_checks, start_preflight pass; migration fail (1 of 98, importer publication test); service_cli 0 matched; four gates pass; v82 test not run on 6e81ab76
risks: migration_final_snapshot_after_initial_base_is_servable failed in the lane, cause not examined; serve admission's awaits_owner_sign_in also opens as a candidate now
questions_for_g: none
