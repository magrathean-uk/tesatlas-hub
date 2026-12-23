## RESULT M06-T03
status: done
summary: `[backup]` config, a service timer with a one-run slot and restart state, and a forwarded `backup-now` verb now call the M06-T01 operation.
summary: The recovery password stays in an owned 0600 file named by `password_file`; it is never in config, requests, state or logs.
summary: Scheduled and manual runs share the slot (overlap gives `backup_running`); refused credentials give `backup_blocked_by_refused_credentials` naming `purge-refused-credentials`.
changes: src/runtime/backup_schedule.rs, src/runtime/backup_schedule/{password,state,tests}.rs, src/runtime/config.rs, src/application/main/{backup,dispatch}.rs; outside the block's list: src/runtime/mod.rs, src/runtime/operator/{cli,authority,channel,admission}.rs, src/application/main.rs, and `backup: Default::default()` in five test files (src/api/server/tests.rs, src/collection/collector/tests/{b3_c7_c,runtime_and_setup,supervised_restart}.rs, src/platform/macos_launch_agent/tests.rs); notes in .plan/work/M06-T03/notes.md; commits 64d0d18, 07990ea, 96c8eba, 2c2f02b, 763ea64
verification: cargo check --locked --tests: pass; cargo test --locked --lib backup_schedule on 763ea64 under run-job, umask 022 (/Volumes/4TB/dev/jobs/hub/M06-T03-verify-2): pass, 14 passed; an earlier run (verify-1) had 2 test-side failures, fixed; verify-repository-layout, verify-provenance, verify-name-policy --strict: pass
risks: The Mac app has no backup status call yet: `backup-now` returns only the report, and the last good generation is held in `backup-schedule.json` with no verb to read it. T04 may need a read-only status command.
risks: Config changes apply on service restart, as for pairing. The blocked-by-credentials case is tested at the error-mapping layer, because the store fixture for it is private to the auth tests.
risks: `backup-now` blocks until the run ends and the CLI forwarding timeout is 180 s, so a very large catalogue could outlast it (the service run continues).
questions_for_g: none
