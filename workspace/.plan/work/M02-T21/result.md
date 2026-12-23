## RESULT M02-T21
status: done
summary: src/storage/setup_marker.rs now refuses a schema-empty hub.sqlite (application_id 0, user_version 0, no schema) when there is no marker and the credential keyring survives. This is the state HubStore::initialize would accept as a new catalogue. The refusal is CatalogueLostWithoutMarker, made before any initialisation.
The check is read-only. Intact current catalogues and pre-marker catalogues, which still get their marker written from them, behave as before. Any other opening error is still left to the start, and nothing changes when there is no keyring. The orphan keyring limit is unchanged, as ruled.
The case is in the pre-marker loss regression at both entry points. Before the fix, the direct Serve kept serving; after the fix, the block verify passes on f24614a.
changes: src/storage/setup_marker.rs, tests/fresh_install_journey.rs (commit f24614a)
verification: pre-fix on 56464d8 plus the test only: `cargo test --locked --test fresh_install_journey fresh_install_journey_pre_marker_catalogue_loss_is_refused -- --test-threads 3` FAIL as expected ("schema-empty: a Hub that must be refused kept serving"). Job m02t21-l-prefix.
`cargo check --locked --tests` pass, no warnings. Layout, provenance and name-policy (--strict) gates pass; `git diff --check` is clean.
Block verify once on f24614a (RUST_TEST_THREADS=3, nice 12, build lock, hostload slot; job /Volumes/4TB/dev/jobs/teslatlas-service/m02t21-l-verify):
- `cargo test --locked idle_start` pass (5 tests)
- `cargo test --locked fresh_install_journey` pass (2 unit, 4 integration)
- `scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests` pass
Evidence: .plan/work/M02-T21/evidence-dec121.md
risks: A schema-empty file that SQLite cannot open read-only is still left to the start (for example one with a hot rollback journal), as other opening errors were before. Any SQLite-readable schema-empty file is refused.
The coordinator's full suite per integrated batch has not been run.
questions_for_g: none
### Findings
Tests per acceptance line:
- Fresh Mac, no window / window then sign-in / start failure / installed Hub unchanged: HubControllerTests, OnboardingWindowControllerTests, HubLocalizationTests (AppKit focused run, pass)
- Round 2, idle start through the start check and Serve admission: idle_start_admits_a_never_configured_data_folder, idle_start_refuses_a_configured_but_broken_hub, idle_start_collection_begins_only_after_sign_in_inside_the_window, idle_start_real_binary_refuses_a_car_with_the_collector_off, idle_start_real_binary_starts_idle_and_is_configured_only_by_sign_in
- Round 3 (1) and (3), the journey on the real binary: fresh_install_journey_sign_in_sets_the_interval_and_collects_only_inside_the_window
- Round 3 (2), durable marker: fresh_install_journey_lost_catalogue_is_refused, fresh_install_journey_marker_absent_passes_and_creates_nothing, fresh_install_journey_marker_refuses_a_missing_empty_or_replaced_catalogue
- Doubles compile-time only, DEC-120 (b): fresh_install_journey_release_configuration_has_no_doubles
- DEC-120 (a): fresh_install_journey_pre_marker_catalogue_loss_is_refused (removed, truncated, replaced; with and without marker loss)
- DEC-121 (this step): fresh_install_journey_pre_marker_catalogue_loss_is_refused, new "schema-empty" case. Start check and direct Serve both refused with "set up before"; the file stays schema-empty (no schema, no new identity), with no marker and no traffic. Covered with and without the backfilled marker lost.
