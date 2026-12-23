## RESULT M03-T27a
status: done
summary: `layer_component` and `unlayer_component` are written with 8 `broken_drive_repair_layer_` tests, committed as 22cd5120 and dafb51fb. Code and tests were never compiled or run: the single lane run (M03-T27a-check-1) got no slot within 20 minutes. This is the brief's `done-unverified` case. The four repository gates pass.
changes: src/import/broken_drive_repair.rs (module line), src/import/broken_drive_repair/layer.rs, src/import/broken_drive_repair/layer_tests.rs, provenance-manifest.json
verification: gates `verify-repository-layout`, `verify-provenance`, `verify-own-code` and `verify-name-policy --strict`: pass. Not run, no slot: `cargo check --locked --all-targets`, `cargo test --locked --lib broken_drive_repair_layer_`, `cargo test --locked --lib broken_drive_repair_plan`, `cargo clippy --locked --all-targets -- -D warnings`.
risks: Nothing compiled, so compile or clippy errors are possible. The layer takes destination temperature counts that T27b must compute from stage and store rows. `effective_start_ms` in the planner and the layered start can differ.
questions_for_g: none
